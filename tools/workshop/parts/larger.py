"""Larger cockpit & vehicle shelf parts: sticks, throttles, helo controls, pedals, wheels, stalks,
shifters, handbrakes, seats, visors, mirrors, door cards, vents, radios, HVAC, glove box, cup holder,
and cabin props (two-way radio, thermos, work gloves, folded map, rubber floor mat, wiper).

All dimensions in true millimetres (`MM`). Mounting / pivot origin is `(0, 0, 0)`.
"""

from __future__ import annotations

import math
from typing import Sequence

import bpy
from mathutils import Matrix, Vector

from .common import MM, PartBuilder, ensure_collection, set_role


def stick_grip(
    style: str = "fighter",
    lod: str = "full",
    name: str = "stick_grip",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Aircraft control stick grip: `style` in `('fighter', 'trainer', 'bush')`. Origin at base of shaft."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if style == "bush":
        # Curved steel tube with ribbed rubber grip and top PTT cap.
        pts = [(0, 0, 0), (0, 22 * MM, 120 * MM), (0, 48 * MM, 260 * MM), (0, 56 * MM, 390 * MM)]
        pb.tube(pts, 11.0 * MM, segs=14, recipe="paint_satin:#3c4238,0.3")
        grip_pts = [(0, 49 * MM, 270 * MM), (0, 56 * MM, 395 * MM)]
        pb.tube(grip_pts, 16.5 * MM, segs=16, recipe="rubber_grip:#1e2024,0.4")
        if not pb.is_light:
            for k in range(8):
                z = 282 * MM + k * 14 * MM
                t = (z - 270 * MM) / 125 * MM
                y = 49 * MM + 7 * MM * t
                pb.torus((0, y, z), 16.8 * MM, 1.4 * MM, seg_u=16, seg_v=6, recipe="rubber_grip:#1b1d21", axis="Z")
        pb.cyl((0, 56 * MM, 395 * MM), (0, 56 * MM, 405 * MM), 8.5 * MM, 8.0 * MM, segs=12, recipe="paint_gloss:#b82420", bevel=1.0 * MM)
        return [pb.build(name, collection=col)]

    # Boot & shaft for fighter / trainer.
    pb.cyl((0, 0, 0), (0, 0, 46 * MM), 34 * MM, 20 * MM, segs=18, recipe="rubber:#222529", bevel=2.0 * MM)
    pb.tube([(0, 0, 35 * MM), (0, 12 * MM, 125 * MM), (0, 16 * MM, 195 * MM)], 13.5 * MM, segs=14, recipe="metal_anodised:#363c42")

    # Contoured ergonomic grip body (lofted organic cross-sections).
    grip_z = [190, 215, 250, 290, 325, 355]
    grip_y = [16, 22, 26, 22, 14, 10]
    rx = [18, 20, 19, 21, 24, 20]
    ry = [22, 25, 24, 28, 30, 22]
    n_u = 16 if not pb.is_light else 10
    rings = []
    for z, cy, a, b in zip(grip_z, grip_y, rx, ry):
        ring = []
        for k in range(n_u):
            ang = math.tau * k / n_u
            ring.append((math.cos(ang) * a * MM, cy * MM + math.sin(ang) * b * MM, z * MM))
        rings.append(ring)
    pb.loft(rings, "plastic_hard:#24282d,0.35", cap0=True, cap1=True)

    # Palm rest shelf + dual-stage front trigger (-Y side).
    pb.box((0, 38 * MM, 212 * MM), (44 * MM, 26 * MM, 11 * MM), "plastic_hard:#282c32", bevel=2.4 * MM)
    pb.box((0, -14 * MM, 314 * MM), (9 * MM, 18 * MM, 28 * MM), "metal_anodised:#3c424a", bevel=1.8 * MM)

    # Top head & hat switches.
    pb.cyl((0, 14 * MM, 350 * MM), (0, 14 * MM, 368 * MM), 11 * MM, 13 * MM, segs=14, recipe="plastic_hard:#2e3238", bevel=1.5 * MM)
    pb.cyl((12 * MM, 24 * MM, 344 * MM), (18 * MM, 30 * MM, 352 * MM), 7.5 * MM, 7.0 * MM, segs=12, recipe="paint_gloss:#b82420", bevel=1.0 * MM)
    if style == "fighter":
        # Extra castle hat, DMS hat, and pinky paddle.
        pb.cyl((-12 * MM, 20 * MM, 340 * MM), (-17 * MM, 25 * MM, 348 * MM), 6.8 * MM, 8.2 * MM, segs=8, recipe="plastic_hard:#363a42", bevel=0.8 * MM)
        pb.box((0, 18 * MM, 370 * MM), (16 * MM, 16 * MM, 6 * MM), "plastic_hard:#32363d", bevel=1.0 * MM, segs=1)
        pb.box((0, -12 * MM, 232 * MM), (10 * MM, 16 * MM, 30 * MM), "metal_bare:#8e949a", bevel=1.2 * MM, segs=1)

    return [pb.build(name, collection=col)]


def throttle_quadrant(
    levers: int = 2,
    lod: str = "full",
    name: str = "throttle_quadrant",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Slotted throttle quadrant box with friction wheel, arc detents, and shaped levers."""
    col = collection or ensure_collection()
    w = (46.0 + levers * 26.0) * MM
    pb = PartBuilder(lod)

    # Slotted housing box.
    pb.box((0, 0, 0), (w, 165 * MM, 95 * MM), "paint_satin:#444a50,0.35", bevel=2.5 * MM)
    # Top slotted guide plate.
    pb.box((0, 0, 50 * MM), (w - 6 * MM, 152 * MM, 6 * MM), "metal_anodised:#2d3238", bevel=1.2 * MM)
    # Side friction knob.
    pb.cyl((w * 0.5, 0, 10 * MM), (w * 0.5 + 16 * MM, 0, 10 * MM), 18 * MM, 16 * MM, segs=18, recipe="plastic_hard:#24272c", bevel=1.5 * MM)

    colors = ["plastic_hard:#24272c", "paint_gloss:#b4241e", "paint_gloss:#2d6ca8"]
    for i in range(levers):
        lx = ((levers - 1) * 0.5 - i) * 26.0 * MM
        ang = math.radians(-18.0 + i * 14.0)
        # Dark slot track.
        pb.box((lx, 0, 53.5 * MM), (8 * MM, 128 * MM, 2 * MM), "rubber:#141618", bevel=0.2 * MM, segs=1)
        # Lever arm + horizontal cylindrical grip knob.
        p0 = (lx, 0, 10 * MM)
        p1 = (lx, -math.sin(ang) * 145 * MM, 10 * MM + math.cos(ang) * 145 * MM)
        pb.cyl(p0, p1, 4.5 * MM, 4.0 * MM, segs=10, recipe="metal_chrome", bevel=0.4 * MM)
        if i == 0:
            pb.cyl((lx - 22 * MM, p1[1], p1[2]), (lx + 22 * MM, p1[1], p1[2]), 14 * MM, 14 * MM, segs=16, recipe=colors[0], bevel=2.5 * MM)
        else:
            pb.sphere(p1, 13.5 * MM, colors[i % len(colors)], segs_u=14, segs_v=10)

    return [pb.build(name, collection=col)]


def cyclic_collective(
    kind: str = "cyclic",
    lod: str = "full",
    name: str = "cyclic_collective",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Helicopter cyclic (S-curved stick) or collective (angled arm with twist throttle & switch head)."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if kind == "collective":
        # Pivot collar + angled arm + rubber twist-grip throttle + angled switch head.
        pb.cyl((-24 * MM, 0, 0), (24 * MM, 0, 0), 22 * MM, 22 * MM, segs=16, recipe="metal_cast:#4a4f55", bevel=2.0 * MM)
        pb.tube([(0, 0, 0), (0, -240 * MM, 145 * MM), (0, -340 * MM, 200 * MM)], 14 * MM, segs=14, recipe="paint_satin:#3c4147")
        # Twist-grip rubber sleeve.
        pb.cyl((0, -185 * MM, 112 * MM), (0, -320 * MM, 189 * MM), 19.5 * MM, 19.5 * MM, segs=18, recipe="rubber_grip:#1e2024,0.35", bevel=2.2 * MM)
        # Switch box head at forward tip.
        pb.box((0, -365 * MM, 218 * MM), (54 * MM, 64 * MM, 46 * MM), "paint_crinkle:#22252a", bevel=3.5 * MM, rot=Matrix.Rotation(math.radians(28), 4, "X"))
        for sx in (-12 * MM, 12 * MM):
            pb.cyl((sx, -355 * MM, 240 * MM), (sx, -350 * MM, 252 * MM), 5.5 * MM, 6.0 * MM, segs=10, recipe="paint_gloss:#d88a18", bevel=0.8 * MM)
        return [pb.build(name, collection=col)]

    # Cyclic: floor boot + S-curved column + multi-switch head.
    pb.cyl((0, 0, 0), (0, 0, 58 * MM), 42 * MM, 22 * MM, segs=18, recipe="rubber:#202327", bevel=2.5 * MM)
    pts = [(0, 0, 45 * MM), (0, -45 * MM, 180 * MM), (0, 15 * MM, 340 * MM), (0, 55 * MM, 445 * MM)]
    pb.tube(pts, 14.0 * MM, segs=14, recipe="paint_satin:#3a4046")
    pb.cyl((0, 50 * MM, 430 * MM), (0, 62 * MM, 555 * MM), 18 * MM, 21 * MM, segs=16, recipe="rubber_grip:#1e2024,0.35", bevel=2.5 * MM)
    pb.box((0, 60 * MM, 565 * MM), (44 * MM, 44 * MM, 32 * MM), "plastic_hard:#262a30", bevel=3.2 * MM)
    pb.cyl((0, 66 * MM, 581 * MM), (0, 66 * MM, 592 * MM), 8.5 * MM, 9.5 * MM, segs=12, recipe="plastic_hard:#363a42", bevel=1.0 * MM)
    pb.cyl((14 * MM, 72 * MM, 574 * MM), (18 * MM, 82 * MM, 578 * MM), 6.0 * MM, 5.5 * MM, segs=10, recipe="paint_gloss:#c82820", bevel=0.8 * MM)
    return [pb.build(name, collection=col)]


def pedals(
    style: str = "car",
    lod: str = "full",
    name: str = "pedals",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Suspended car pedals (clutch, brake, accelerator — separate pivotable objects) or aircraft rudder pedals."""
    col = collection or ensure_collection()

    if style == "rudder":
        pb = PartBuilder(lod)
        pb.cyl((-240 * MM, 0, 0), (240 * MM, 0, 0), 15 * MM, 15 * MM, segs=14, recipe="metal_anodised:#3a4046", bevel=1.0 * MM)
        for sx in (-1, 1):
            px = sx * 175 * MM
            pb.tube([(px, 0, 0), (px, 35 * MM, 90 * MM), (px, 45 * MM, 165 * MM)], 11 * MM, segs=12, recipe="metal_bare:#92989e")
            pb.box((px, 50 * MM, 145 * MM), (88 * MM, 14 * MM, 155 * MM), "metal_cast:#6a7076,0.3", bevel=2.5 * MM, rot=Matrix.Rotation(math.radians(-16), 4, "X"))
            for r_i in range(5):
                pb.box((px, 57 * MM, 98 * MM + r_i * 22 * MM), (74 * MM, 4 * MM, 6 * MM), "rubber_grip:#202327", bevel=0.8 * MM, segs=1, rot=Matrix.Rotation(math.radians(-16), 4, "X"))
        return [pb.build(name, collection=col)]

    # Car suspended 3-pedal cluster (each pedal pivots around X at Z = 0, Y = 0).
    # In +X left frame: clutch (+120 mm left), brake (0 mm), gas (-115 mm right).
    specs = [
        ("clutch", 120 * MM, 62 * MM, 74 * MM, -240 * MM, 28 * MM, "rubber_grip:#202226,0.4", True),
        ("brake", 0.0, 96 * MM, 68 * MM, -242 * MM, 36 * MM, "rubber_grip:#202226,0.4", True),
        ("gas", -115 * MM, 48 * MM, 128 * MM, -258 * MM, 4 * MM, "plastic_hard:#282c31,0.35", False),
    ]
    objs: list[bpy.types.Object] = []
    for pname, px, pw, ph, pz, py, pad_rec, ribbed in specs:
        pb = PartBuilder(lod)
        # Pivot boss & cranked steel arm from (0, 0, 0) down to pad.
        pb.cyl((-12 * MM, 0, 0), (12 * MM, 0, 0), 10 * MM, 10 * MM, segs=12, recipe="metal_anodised:#3a4046", bevel=0.8 * MM)
        pb.tube([(0, 0, 0), (0, py * 0.45, pz * 0.52), (0, py - 8 * MM, pz)], 6.5 * MM, segs=10, recipe="metal_bare:#7a8086")
        rot = Matrix.Rotation(math.radians(-24.0), 4, "X")
        pb.box((0, py, pz), (pw, 12 * MM, ph), pad_rec, bevel=2.2 * MM, rot=rot)
        if ribbed and not pb.is_light:
            for k in range(5):
                dz = (k - 2) * (ph * 0.17)
                pb.box((0, py + 6.5 * MM, pz + dz), (pw - 10 * MM, 2.6 * MM, 3.2 * MM), "rubber:#1a1c20", bevel=0.5 * MM, segs=1, rot=rot)
        o = pb.build(f"{name}_{pname}", collection=col, location=(px, 0.0, 0.0))
        set_role(o, f"pedal_{pname}", axis=[1.0, 0.0, 0.0], min_deg=0.0, max_deg=24.0)
        objs.append(o)
    return objs


def steering_wheel(
    style: str = "truck",
    radius_mm: float | None = None,
    lod: str = "full",
    name: str = "steering_wheel",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Steering wheel (`style` in `('truck', 'sport', 'kart')`).

    Faces +Y (toward driver), pivots around Y axis (column axis in local space).
    Default truck radius = 190 mm (matches `HandWheel` in driven.rs).
    """
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if style == "kart":
        R = (radius_mm or 140.0) * MM
        r_grip = 15.0 * MM
        pb.torus((0, 0, 0), R, r_grip, seg_u=36, seg_v=12, recipe="rubber_grip:#1e2024,0.35", axis="Y")
        for ang in (0.0, math.pi, -math.pi * 0.5):
            cx, cz = math.cos(ang), math.sin(ang)
            pb.tube([(cx * 28 * MM, -16 * MM, cz * 28 * MM), (cx * (R - 5 * MM), 0, cz * (R - 5 * MM))], 9.0 * MM, segs=10, recipe="metal_anodised:#3a4046")
        pb.cyl((0, -24 * MM, 0), (0, -8 * MM, 0), 34 * MM, 32 * MM, segs=20, recipe="metal_anodised:#2e3339", bevel=1.8 * MM)
        return [pb.build(name, collection=col)]

    if style == "sport":
        R = (radius_mm or 178.0) * MM
        r_grip = 16.5 * MM
        pb.torus((0, 0, 0), R, r_grip, seg_u=44, seg_v=14, recipe="leather:#25272b,0.35", axis="Y")
        # 12 o'clock yellow/orange centering band.
        pb.torus((0, 0, 0), R, r_grip + 0.9 * MM, seg_u=8, seg_v=12, recipe="paint_gloss:#d87818", axis="Y", arc=(math.pi * 0.47, math.pi * 0.53))
        # Three dished brushed anodised spokes.
        for ang in (math.radians(174), math.radians(6), math.radians(-90)):
            ca, sa = math.cos(ang), math.sin(ang)
            rot = Matrix.Rotation(-ang + math.pi * 0.5, 4, "Y")
            p_mid = (ca * R * 0.52, -16 * MM, sa * R * 0.52)
            pb.box(p_mid, (26 * MM, 6 * MM, R * 0.78), "metal_anodised:#454c54,0.2", bevel=1.6 * MM, rot=rot)
        # 6-bolt boss hub & horn button.
        pb.cyl((0, -34 * MM, 0), (0, -14 * MM, 0), 50 * MM, 48 * MM, segs=24, recipe="metal_anodised:#2b3036", bevel=2.0 * MM)
        pb.cyl((0, -14 * MM, 0), (0, -6 * MM, 0), 34 * MM, 32 * MM, segs=24, recipe="plastic_hard:#202328", bevel=1.5 * MM)
        if not pb.is_light:
            for k in range(6):
                a = math.tau * k / 6
                pb.screw_head((math.cos(a) * 41 * MM, -14 * MM, math.sin(a) * 41 * MM), 2.8 * MM, 1.5 * MM, "metal_chrome")
        o = pb.build(name, collection=col)
        set_role(o, "steering_wheel", axis=[0.0, 0.0, 1.0], min_deg=-540.0, max_deg=540.0)
        return [o]

    # 1990s working pickup truck wheel (R = 190 mm, true 28 mm grip rim, low-swept spokes leaving all dials open).
    R = (radius_mm or 190.0) * MM
    r_grip = 14.0 * MM
    # Deep charcoal-black worn rubber/vinyl rim (28 mm diameter, slim and realistic).
    pb.torus((0, 0, 0), R, r_grip, seg_u=48, seg_v=14, recipe="rubber_grip:#24272d,0.52", axis="Y", minor_y_scale=1.02)
    # Crisp moulded grip seam grooves at 10, 2, 4 & 8 o'clock.
    if not pb.is_light:
        for ang in (math.radians(30), math.radians(150), math.radians(-30), math.radians(-150)):
            ca, sa = math.cos(ang), math.sin(ang)
            pb.cyl(
                (ca * (R - r_grip * 0.96), -1.5 * MM, sa * (R - r_grip * 0.96)),
                (ca * (R + r_grip * 0.96), -1.5 * MM, sa * (R + r_grip * 0.96)),
                1.6 * MM, 1.6 * MM, segs=8, recipe="rubber:#131518", bevel=0.2 * MM,
            )

    # Rear column hub shroud (compact so it never clips upper instrument gauges).
    pb.cyl((0, -50 * MM, 0), (0, -14 * MM, 0), 44 * MM, 48 * MM, segs=24, recipe="plastic_hard:#1f2227,0.32", bevel=2.5 * MM)

    # Four sturdy low-swept spokes (2 horizontal-low + 2 lower-V) keeping upper gauge view wide open.
    for sx in (-1, 1):
        pts_h = [
            (sx * 48 * MM, -10 * MM, -14 * MM),
            (sx * 112 * MM, -6 * MM, -18 * MM),
            (sx * (R - 5 * MM), 0.0, -24 * MM),
        ]
        pb.tube(pts_h, [14.5 * MM, 12.0 * MM, 11.0 * MM], segs=12, recipe="plastic_soft:#262930,0.36")
        # Cruise-control tactile pod tucked cleanly on each main spoke.
        pb.box((sx * 106 * MM, 4.5 * MM, -16 * MM), (36 * MM, 9.5 * MM, 19 * MM), "plastic_hard:#1b1e23", bevel=1.6 * MM)
        for j in (-1, 1):
            pb.box((sx * (106 + j * 9.5) * MM, 10.0 * MM, -16 * MM), (11 * MM, 3.2 * MM, 12 * MM), "plastic_hard:#2e333a", bevel=0.8 * MM, segs=1)
        # Lower angled support spoke.
        pts_l = [
            (sx * 28 * MM, -12 * MM, -42 * MM),
            (sx * 44 * MM, -6 * MM, -110 * MM),
            (sx * 54 * MM, 0.0, -(R - 12 * MM)),
        ]
        pb.tube(pts_l, [12.0 * MM, 10.2 * MM, 9.5 * MM], segs=10, recipe="plastic_soft:#262930,0.36")

    # Sculpted outer hub collar behind the floating center horn pad (creates a real dark horn-pad crease!).
    collar_pts = [
        (-66 * MM, 13 * MM), (-73 * MM, -16 * MM), (-55 * MM, -48 * MM),
        (55 * MM, -48 * MM), (73 * MM, -16 * MM), (66 * MM, 13 * MM),
        (38 * MM, 23 * MM), (-38 * MM, 23 * MM),
    ]
    pb.prism_xz(collar_pts, -15 * MM, 5 * MM, "plastic_hard:#1d2025,0.32", bevel=4.0 * MM, segs=2)
    # Recessed 2 mm dark shadow crease separating hub shroud from the pressable padded horn cover.
    gap_pts = [
        (-62 * MM, 10 * MM), (-68 * MM, -15 * MM), (-51 * MM, -44 * MM),
        (51 * MM, -44 * MM), (68 * MM, -15 * MM), (62 * MM, 10 * MM),
        (35 * MM, 19 * MM), (-35 * MM, 19 * MM),
    ]
    pb.prism_xz(gap_pts, 4 * MM, 8 * MM, "rubber:#111316", bevel=1.0 * MM, segs=1)
    # Sculpted soft-padded horn cover (crowned front face, perimeter stitch/seam, plain horn markings — no brand!).
    pad_pts = [
        (-59 * MM, 8 * MM), (-65 * MM, -15 * MM), (-48 * MM, -41 * MM),
        (48 * MM, -41 * MM), (65 * MM, -15 * MM), (59 * MM, 8 * MM),
        (33 * MM, 16 * MM), (-33 * MM, 16 * MM),
    ]
    pb.prism_xz(pad_pts, 6 * MM, 15 * MM, "vinyl_coaming:#2c3037,0.42", bevel=4.8 * MM, segs=3)
    # Subtle crowned inner bolster panel on the horn pad face + crisp lower seam crease.
    crown_pts = [
        (-49 * MM, 4 * MM), (-54 * MM, -13 * MM), (-40 * MM, -33 * MM),
        (40 * MM, -33 * MM), (54 * MM, -13 * MM), (49 * MM, 4 * MM),
        (27 * MM, 10 * MM), (-27 * MM, 10 * MM),
    ]
    pb.prism_xz(crown_pts, 13.5 * MM, 16.8 * MM, "vinyl_coaming:#30343c,0.40", bevel=2.8 * MM, segs=2)
    # Clean horizontal moulded crease line across the lower third of the horn pad (no badge or maker emblem!).
    pb.box((0, 16.6 * MM, -18 * MM), (78 * MM, 1.4 * MM, 2.2 * MM), "rubber:#16181c", bevel=0.3 * MM, segs=1)
    # Two small tactile thumb-press horn dimples on the left & right flanks of the horn cover.
    for sx in (-1, 1):
        pb.box((sx * 43 * MM, 16.5 * MM, -6 * MM), (9.5 * MM, 1.5 * MM, 12.0 * MM), "plastic_soft:#23262c", bevel=0.8 * MM, segs=1)
    # Small plain debossed horn-trumpet icon in matching dark tone (no brand, no chrome rectangle).
    pb.cyl((-4 * MM, 16.8 * MM, -4 * MM), (5 * MM, 16.8 * MM, -4 * MM), 1.4 * MM, 3.6 * MM, segs=10, recipe="rubber:#1b1e23", bevel=0.3 * MM)

    o = pb.build(name, collection=col)
    set_role(o, "steering_wheel", axis=[0.0, 0.0, 1.0], min_deg=-540.0, max_deg=540.0)
    return [o]


def column_stalks(
    lod: str = "full",
    name: str = "column_stalks",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Steering column shroud plus left multifunction turn/wiper stalk and right wiper/hazard stalk (separate moving objects)."""
    col = collection or ensure_collection()

    # Column shroud (compact 43 mm radius so upper instrument cluster stays completely visible).
    sb = PartBuilder(lod)
    sb.cyl((0, -185 * MM, 0), (0, 0, 0), 42 * MM, 44 * MM, segs=24, recipe="plastic_hard:#22252a,0.3", bevel=3.5 * MM)
    # Hazard flasher button on top of column shroud.
    sb.box((0, -45 * MM, 45 * MM), (20 * MM, 18 * MM, 8 * MM), "paint_gloss:#b82420", bevel=1.5 * MM, segs=1)
    shroud = sb.build(f"{name}_shroud", collection=col)

    # Left stalk (+X side, turn signal & wipers) pivoting at (+38 mm, -34 mm, 6 mm).
    lb = PartBuilder(lod)
    lb.tube([(0, 0, 0), (85 * MM, 18 * MM, 14 * MM), (145 * MM, 32 * MM, 26 * MM)], [5.2 * MM, 4.9 * MM, 6.0 * MM], segs=12, recipe="plastic_hard:#202328,0.3")
    lb.cyl((110 * MM, 24 * MM, 19 * MM), (156 * MM, 35 * MM, 29 * MM), 8.0 * MM, 9.0 * MM, segs=14, recipe="plastic_hard:#282c32,0.35", bevel=1.8 * MM)
    lb.cyl((154 * MM, 34.5 * MM, 28.5 * MM), (164 * MM, 37 * MM, 30.5 * MM), 7.2 * MM, 6.2 * MM, segs=12, recipe="lettering:#d8d4c8", bevel=0.8 * MM)
    left_stalk = lb.build(f"{name}_left", collection=col, location=(38 * MM, -34 * MM, 6 * MM))
    set_role(left_stalk, "stalk_left", axis=[0.0, 0.0, 1.0], min_deg=-18.0, max_deg=18.0)

    # Right stalk (-X side, wiper / cruise / washer) pivoting at (-38 mm, -34 mm, 6 mm).
    rb = PartBuilder(lod)
    rb.tube([(0, 0, 0), (-82 * MM, 16 * MM, 16 * MM), (-138 * MM, 28 * MM, 28 * MM)], [5.2 * MM, 4.9 * MM, 6.0 * MM], segs=12, recipe="plastic_hard:#202328,0.3")
    rb.cyl((-106 * MM, 21 * MM, 21 * MM), (-148 * MM, 30 * MM, 30 * MM), 7.8 * MM, 8.6 * MM, segs=14, recipe="plastic_hard:#282c32,0.35", bevel=1.8 * MM)
    right_stalk = rb.build(f"{name}_right", collection=col, location=(-38 * MM, -34 * MM, 6 * MM))
    set_role(right_stalk, "stalk_right", axis=[0.0, 0.0, 1.0], min_deg=-18.0, max_deg=18.0)

    return [shroud, left_stalk, right_stalk]


def gear_lever(
    style: str = "floor",
    lod: str = "full",
    name: str = "gear_lever",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Gear lever: `style` in `('column', 'floor', 'range')`. Origin at pivot."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if style == "column":
        # Automatic column shifter: chrome cranked stalk projecting toward -X (right of column), bulb grip, O/D button.
        pts = [(0, 0, 0), (-75 * MM, 15 * MM, 25 * MM), (-145 * MM, 36 * MM, 52 * MM), (-195 * MM, 52 * MM, 58 * MM)]
        pb.tube(pts, [6.5 * MM, 6.0 * MM, 6.0 * MM, 6.5 * MM], segs=12, recipe="metal_chrome")
        pb.cyl((-152 * MM, 38 * MM, 53 * MM), (-212 * MM, 58 * MM, 60 * MM), 11 * MM, 14 * MM, segs=16, recipe="rubber_grip:#222529,0.4", bevel=3.0 * MM)
        pb.cyl((-210 * MM, 57.5 * MM, 59.8 * MM), (-218 * MM, 60 * MM, 60.5 * MM), 6.5 * MM, 6.0 * MM, segs=12, recipe="plastic_hard:#484d54", bevel=1.0 * MM)
        o = pb.build(name, collection=col)
        set_role(o, "gear_lever", axis=[0.0, 0.0, 1.0], min_deg=-22.0, max_deg=22.0)
        return [o]

    if style == "range":
        # 4WD transfer case Hi/N/Lo lever: pleated rubber floor boot + short rod + round textured knob.
        for k in range(4):
            z0 = k * 17 * MM
            r0 = (44 - k * 6) * MM
            pb.cyl((0, 0, z0), (0, 0, z0 + 18 * MM), r0, r0 - 7 * MM, segs=16, recipe="rubber:#202327", bevel=1.5 * MM)
        pb.tube([(0, 0, 55 * MM), (0, 22 * MM, 155 * MM), (0, 32 * MM, 225 * MM)], 7.0 * MM, segs=12, recipe="metal_anodised:#353a40")
        pb.sphere((0, 34 * MM, 240 * MM), 21 * MM, "rubber_grip:#222529,0.35", segs_u=18, segs_v=12)
        pb.cyl((0, 34 * MM, 256 * MM), (0, 34 * MM, 261 * MM), 13 * MM, 12 * MM, segs=16, recipe="decal:#34383e", bevel=0.8 * MM)
        o = pb.build(name, collection=col)
        set_role(o, "range_lever", axis=[1.0, 0.0, 0.0], min_deg=-15.0, max_deg=15.0)
        return [o]

    # Classic 5-speed manual truck floor gearstick (1 2 3 4 5 R): brushed metal surround bezel, pleated rubber gaiter,
    # chrome lower collar, long cranked shaft, ergonomic dark leather knob with satin shift pattern cap.
    pb.box((0, 0, 4 * MM), (142 * MM, 160 * MM, 9 * MM), "plastic_hard:#24272c,0.32", bevel=2.5 * MM)
    pb.box((0, 0, 9.2 * MM), (124 * MM, 140 * MM, 3.0 * MM), "metal_bare:#9aa0a6,0.22", bevel=1.0 * MM, segs=1)
    for k in range(5):
        z0 = 9 * MM + k * 20 * MM
        r0 = (54 - k * 6.5) * MM
        pb.cyl((0, 0, z0), (0, 0, z0 + 21 * MM), r0, r0 - 7.5 * MM, segs=18, recipe="rubber:#1f2226,0.32", bevel=1.8 * MM)
    pb.tube([(0, 0, 96 * MM), (0, 34 * MM, 265 * MM), (0, 62 * MM, 396 * MM)], 8.5 * MM, segs=14, recipe="metal_chrome")
    # Chrome lock collar directly beneath the shift knob.
    pb.cyl((0, 62 * MM, 392 * MM), (0, 64 * MM, 405 * MM), 12.5 * MM, 15.0 * MM, segs=16, recipe="metal_chrome", bevel=1.0 * MM)
    # Ergonomic pear-shaped manual shift knob with crisp recessed satin cap.
    pb.sphere((0, 66 * MM, 424 * MM), 23 * MM, "leather:#2a2826,0.45", segs_u=20, segs_v=14, scale=(0.95, 1.05, 1.18))
    pb.cyl((0, 68 * MM, 448 * MM), (0, 68 * MM, 452 * MM), 14 * MM, 13 * MM, segs=18, recipe="metal_bare:#a6acb2,0.18", bevel=0.8 * MM)
    o = pb.build(name, collection=col)
    set_role(o, "gear_lever", axis=[1.0, 0.0, 0.0], min_deg=-14.0, max_deg=14.0, axis2=[0.0, 0.0, 1.0], min2_deg=-12.0, max2_deg=12.0)
    return [o]


def hand_brake(
    style: str = "lever",
    lod: str = "full",
    name: str = "hand_brake",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Parking brake: console pull lever with thumb button, or truck under-dash T-release & foot pedal."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if style == "foot":
        pb.tube([(0, 0, 0), (0, 35 * MM, -120 * MM), (0, 60 * MM, -210 * MM)], 7.0 * MM, segs=10, recipe="metal_anodised:#34383e")
        pb.box((0, 65 * MM, -215 * MM), (54 * MM, 14 * MM, 44 * MM), "rubber_grip:#202226", bevel=2.0 * MM)
        o = pb.build(name, collection=col)
        set_role(o, "hand_brake", axis=[1.0, 0.0, 0.0], min_deg=0.0, max_deg=25.0)
        return [o]

    # Floor/console handbrake lever pivoting around X at origin.
    pb.box((0, 0, 6 * MM), (44 * MM, 185 * MM, 14 * MM), "plastic_hard:#25292e", bevel=2.2 * MM)
    pb.box((0, 0, 26 * MM), (28 * MM, 125 * MM, 36 * MM), "rubber:#1d2024", bevel=4.0 * MM)
    pb.tube([(0, -25 * MM, 15 * MM), (0, -145 * MM, 72 * MM), (0, -245 * MM, 118 * MM)], [9 * MM, 12 * MM, 13 * MM], segs=14, recipe="rubber_grip:#222529,0.4")
    # Chrome release button at front tip.
    pb.cyl((0, -242 * MM, 116 * MM), (0, -264 * MM, 126 * MM), 8.5 * MM, 7.5 * MM, segs=14, recipe="metal_chrome", bevel=1.2 * MM)
    o = pb.build(name, collection=col)
    set_role(o, "hand_brake", axis=[1.0, 0.0, 0.0], min_deg=0.0, max_deg=32.0)
    return [o]


def seat(
    style: str = "truck_bench",
    width_mm: float | None = None,
    lod: str = "full",
    cloth_recipe: str = "cloth_seat:#7a6856,0.38",
    trim_recipe: str = "vinyl_coaming:#6b5846,0.34",
    accent_recipe: str = "cloth_seat:#4e4035,0.40",
    name: str = "seat",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Seat (`style` in `('truck_bench', 'rally_bucket', 'ejection', 'bush')`).

    Origin at bottom center of seat cushion; occupant faces -Y (forward).
    """
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    if style == "truck_bench":
        # 1990s wide pickup bench seat (1540 mm wide): steel riser frame, thick cushion, two-tone patterned tweed
        # cloth center with contrasting quilted ribs, saddle-brown vinyl outer bolsters, chrome headrest posts.
        W = (width_mm or 1540.0) * MM
        # Under-seat steel riser & slider rails.
        for sx in (-0.36, 0.36):
            pb.box((sx * W, 0, -90 * MM), (45 * MM, 460 * MM, 160 * MM), "metal_anodised:#2e3238", bevel=2.0 * MM, segs=1)
        # Main lower bench base (vinyl sides) + soft contoured cloth cushion pillows (driver, center, passenger).
        pb.box((0, 0, 58 * MM), (W, 530 * MM, 138 * MM), trim_recipe, bevel=24 * MM, segs=3)
        for cx, cw in ((W * 0.31, W * 0.32), (0.0, W * 0.25), (-W * 0.31, W * 0.32)):
            pb.box((cx, -14 * MM, 126 * MM), (cw, 465 * MM, 38 * MM), cloth_recipe, bevel=16 * MM, segs=3)
            # Contrasting woven center stripe & transverse pleats giving a real patterned 1990s bench cloth look.
            pb.box((cx, -14 * MM, 144 * MM), (cw * 0.44, 440 * MM, 6 * MM), accent_recipe, bevel=3.0 * MM, segs=1)
            if not pb.is_light:
                for p_i in range(4):
                    py = -165 * MM + p_i * 105 * MM
                    pb.box((cx, py, 146.5 * MM), (cw - 24 * MM, 5.0 * MM, 3.0 * MM), trim_recipe, bevel=0.8 * MM, segs=1)
        # Upright slightly reclined backrest (leaning back +Y) with contoured stitched cloth pillows.
        back_rot = Matrix.Rotation(math.radians(-13.0), 4, "X")
        pb.box((0, 265 * MM, 375 * MM), (W - 20 * MM, 145 * MM, 540 * MM), trim_recipe, bevel=26 * MM, segs=3, rot=back_rot)
        for cx, cw, ch in ((W * 0.31, W * 0.31, 455 * MM), (0.0, W * 0.24, 380 * MM), (-W * 0.31, W * 0.31, 455 * MM)):
            pb.box((cx, 198 * MM, 372 * MM), (cw, 48 * MM, ch), cloth_recipe, bevel=18 * MM, segs=3, rot=back_rot)
            pb.box((cx, 174 * MM, 372 * MM), (cw * 0.44, 8 * MM, ch - 36 * MM), accent_recipe, bevel=4.0 * MM, segs=1, rot=back_rot)
            if not pb.is_light:
                for p_i in range(4):
                    pz = 235 * MM + p_i * 88 * MM
                    pb.box((cx, 171 * MM, pz), (cw - 28 * MM, 4.0 * MM, 5.0 * MM), trim_recipe, bevel=0.8 * MM, segs=1, rot=back_rot)
        # Outer side bolsters.
        for sx in (-0.45, 0.45):
            pb.box((sx * W, 196 * MM, 365 * MM), (95 * MM, 56 * MM, 445 * MM), trim_recipe, bevel=20 * MM, segs=2, rot=back_rot)
        # Twin adjustable saddle headrests on chrome posts (at driver/passenger centers +-400 mm).
        for sx in (-400 * MM, 400 * MM):
            for px in (-65 * MM, 65 * MM):
                pb.cyl((sx + px, 325 * MM, 620 * MM), (sx + px, 340 * MM, 690 * MM), 6.5 * MM, 6.5 * MM, segs=10, recipe="metal_chrome", bevel=0.5 * MM)
            pb.box((sx, 336 * MM, 755 * MM), (275 * MM, 118 * MM, 185 * MM), trim_recipe, bevel=26 * MM, segs=3, rot=back_rot)
        return [pb.build(name, collection=col)]

    if style == "rally_bucket":
        W = (width_mm or 510.0) * MM
        # Side mounting steel brackets.
        for sx in (-1, 1):
            pb.box((sx * 225 * MM, 10 * MM, -45 * MM), (8 * MM, 390 * MM, 110 * MM), "metal_anodised:#2a2e34", bevel=1.5 * MM, segs=1)
        # Shell base + high thigh bolsters.
        pb.box((0, -25 * MM, 45 * MM), (W, 470 * MM, 92 * MM), "cloth_seat:#2a2e34,0.35", bevel=20 * MM, segs=2)
        for sx in (-1, 1):
            pb.box((sx * (W * 0.44), -35 * MM, 125 * MM), (78 * MM, 420 * MM, 130 * MM), "cloth_seat:#25282e", bevel=22 * MM, segs=2)
        # Contoured tall backrest + shoulder wings + harness slots.
        back_rot = Matrix.Rotation(math.radians(-16.0), 4, "X")
        pb.box((0, 235 * MM, 445 * MM), (W - 20 * MM, 105 * MM, 790 * MM), "cloth_seat:#282c32,0.35", bevel=26 * MM, segs=3, rot=back_rot)
        for sx in (-1, 1):
            pb.box((sx * (W * 0.44), 192 * MM, 390 * MM), (82 * MM, 115 * MM, 540 * MM), "cloth_seat:#23262c", bevel=24 * MM, segs=2, rot=back_rot)
            pb.box((sx * 95 * MM, 195 * MM, 650 * MM), (62 * MM, 32 * MM, 44 * MM), "plastic_hard:#191b1f", bevel=3.0 * MM, segs=1, rot=back_rot)
        return [pb.build(name, collection=col)]

    if style == "ejection":
        W = (width_mm or 500.0) * MM
        # Armoured seat bucket, cushion, headbox, parachute pack, yellow/black ejection handle.
        pb.box((0, 0, 50 * MM), (W, 460 * MM, 100 * MM), "metal_anodised:#3a4048,0.3", bevel=10 * MM)
        pb.box((0, -10 * MM, 108 * MM), (W - 60 * MM, 400 * MM, 42 * MM), "cloth_seat:#4b5046,0.4", bevel=12 * MM)
        back_rot = Matrix.Rotation(math.radians(-18.0), 4, "X")
        pb.box((0, 240 * MM, 480 * MM), (W - 30 * MM, 140 * MM, 840 * MM), "metal_anodised:#383e45,0.3", bevel=12 * MM, rot=back_rot)
        pb.box((0, 175 * MM, 420 * MM), (W - 90 * MM, 55 * MM, 520 * MM), "cloth_seat:#484d44,0.4", bevel=14 * MM, rot=back_rot)
        # Headbox & twin rails.
        pb.box((0, 295 * MM, 865 * MM), (290 * MM, 155 * MM, 210 * MM), "paint_satin:#42484f", bevel=12 * MM, rot=back_rot)
        # Center yellow/black ejection pull loop between thighs.
        pb.torus((0, -245 * MM, 102 * MM), 34 * MM, 8.0 * MM, seg_u=18, seg_v=8, recipe="hazard:#d8a418", axis="Z")
        return [pb.build(name, collection=col)]

    # Bush aircraft tubular frame + laced canvas sling seat.
    W = (width_mm or 460.0) * MM
    for sx in (-1, 1):
        pb.tube([
            (sx * W * 0.48, -210 * MM, 35 * MM),
            (sx * W * 0.48, 190 * MM, 25 * MM),
            (sx * W * 0.48, 285 * MM, 560 * MM),
        ], 11 * MM, segs=12, recipe="paint_satin:#3c4238")
    pb.tube([(-W * 0.48, -210 * MM, 35 * MM), (W * 0.48, -210 * MM, 35 * MM)], 11 * MM, segs=12, recipe="paint_satin:#3c4238")
    pb.tube([(-W * 0.48, 285 * MM, 560 * MM), (W * 0.48, 285 * MM, 560 * MM)], 11 * MM, segs=12, recipe="paint_satin:#3c4238")
    pb.box((0, -10 * MM, 55 * MM), (W - 24 * MM, 395 * MM, 48 * MM), "cloth_seat:#72644e,0.4", bevel=14 * MM)
    pb.box((0, 232 * MM, 300 * MM), (W - 24 * MM, 44 * MM, 490 * MM), "cloth_seat:#72644e,0.4", bevel=14 * MM, rot=Matrix.Rotation(math.radians(-11), 4, "X"))
    return [pb.build(name, collection=col)]


def sun_visor(
    width_mm: float = 355.0,
    height_mm: float = 132.0,
    side: str = "left",
    recipe: str = "vinyl_coaming:#646058,0.25",
    lod: str = "full",
    name: str = "sun_visor",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Padded sun visor blade with swivel hinge rod, ceiling mount, and clip tab. Pivots around X along top edge."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    s = 1.0 if side == "left" else -1.0
    pb = PartBuilder(lod)

    # Swivel rod along top edge (Z = 0) + outboard mounting elbow & bracket.
    pb.cyl((-w * 0.5, 0, 0), (w * 0.5, 0, 0), 4.8 * MM, 4.8 * MM, segs=10, recipe="metal_chrome", bevel=0.5 * MM)
    pb.tube([(s * w * 0.5, 0, 0), (s * (w * 0.5 + 16 * MM), 0, 24 * MM)], 5.2 * MM, segs=10, recipe="metal_chrome")
    pb.box((s * (w * 0.5 + 16 * MM), 0, 32 * MM), (36 * MM, 32 * MM, 8 * MM), "plastic_hard:#504e48", bevel=1.5 * MM, segs=1)
    # Inboard retention clip tab.
    pb.cyl((-s * (w * 0.44), 0, 0), (-s * (w * 0.44), 0, 24 * MM), 5.5 * MM, 7.0 * MM, segs=10, recipe="plastic_hard:#504e48", bevel=1.0 * MM)

    # Padded visor blade hanging down from Z = 0 to Z = -h.
    pb.box((0, 0, -h * 0.52), (w - 14 * MM, 17 * MM, h), recipe, bevel=6.5 * MM, segs=3)
    # Subtle perimeter stitched bead.
    if not pb.is_light:
        pb.box((0, 8.8 * MM, -h * 0.52), (w - 30 * MM, 1.2 * MM, h - 16 * MM), "plastic_soft:#58544d", bevel=0.4 * MM, segs=1)
    # Warning / maintenance placard pocket on the inner face.
    pb.box((s * 40 * MM, 9.2 * MM, -h * 0.52), (110 * MM, 0.8 * MM, 58 * MM), "decal:#c8c2b4,0.2", bevel=0.3 * MM, segs=1)

    o = pb.build(name, collection=col)
    set_role(o, f"sun_visor_{side}", axis=[1.0, 0.0, 0.0], min_deg=-15.0, max_deg=95.0)
    return [o]


def rearview_mirror(
    width_mm: float = 212.0,
    height_mm: float = 62.0,
    lod: str = "full",
    name: str = "rearview_mirror",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Interior rearview mirror with bevelled bezel, day/night flip tab, articulated stalk, and silvered glass."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)

    # Tapered trapezoidal mirror shell (back -Y, face +Y).
    pts = [
        (-w * 0.50, -h * 0.44), (w * 0.50, -h * 0.44),
        (w * 0.46, h * 0.48), (-w * 0.46, h * 0.48),
    ]
    pb.prism_xz(pts, -22 * MM, 2 * MM, "plastic_hard:#222529,0.25", bevel=4.5 * MM, segs=3)
    # Dark inner rubber gasket lip.
    pb.box((0, 2.2 * MM, 0), (w * 0.94, 2.4 * MM, h * 0.88), "rubber:#16181c", bevel=1.0 * MM, segs=1)
    # Silvered mirror glass pane (chrome/mirror recipe).
    pb.box((0, 3.2 * MM, 0), (w * 0.90, 1.2 * MM, h * 0.82), "metal_chrome:#cfd8de,0.0", bevel=0.3 * MM, segs=1)
    # Bottom day/night anti-glare flip tab.
    pb.box((0, -2 * MM, -h * 0.52 - 5 * MM), (34 * MM, 14 * MM, 12 * MM), "plastic_hard:#2c3036", bevel=2.0 * MM, segs=1)
    # Articulated ball-joint stalk going forward/up to windscreen header mount button.
    pb.sphere((0, -24 * MM, 2 * MM), 11 * MM, "metal_anodised:#2e3238", segs_u=12, segs_v=8)
    pb.tube([(0, -24 * MM, 2 * MM), (0, -56 * MM, 48 * MM), (0, -35 * MM, 120 * MM)], [9 * MM, 8 * MM, 10 * MM], segs=12, recipe="metal_anodised:#2c3036")
    pb.box((0, -30 * MM, 126 * MM), (30 * MM, 26 * MM, 14 * MM), "plastic_hard:#222529", bevel=2.0 * MM, segs=1)

    o = pb.build(name, collection=col)
    set_role(o, "rearview_mirror", axis=[1.0, 0.0, 0.0], min_deg=-15.0, max_deg=15.0)
    return [o]


def door_card(
    side: str = "left",
    length_mm: float = 1120.0,
    height_mm: float = 560.0,
    trim_recipe: str = "plastic_soft:#907d68,0.32",
    insert_recipe: str = "cloth_seat:#72604f,0.36",
    bolster_recipe: str = "vinyl_coaming:#2a2c31,0.35",
    armrest_recipe: str = "vinyl_coaming:#6b5948,0.35",
    lod: str = "full",
    name: str = "door_card",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """1990s pickup inner door card with dark upper sill bolster, warm two-tone lower panel, stitched cloth insert,
    armrest/pull, recessed chrome door latch, manual window crank with spinning knob, map pocket, speaker grille, and lock pin.

    Built facing +Y (inward toward cabin) with length along X and height along Z.
    Place rotated ±90 deg around Z on left/right doors.
    """
    col = collection or ensure_collection()
    L, H = length_mm * MM, height_mm * MM
    # When rotated +90 deg Z (left door facing inward -X), local -X points forward (-Y).
    # When rotated -90 deg Z (right door facing inward +X), local +X points forward (-Y).
    s = -1.0 if side == "left" else 1.0  # forward direction in local X
    pb = PartBuilder(lod)

    # Backing main panel (warm lower two-tone) & dark charcoal upper rolled window-sill bolster.
    pb.box((0, 10 * MM, 0), (L, 20 * MM, H), trim_recipe, bevel=4.5 * MM)
    pb.box((0, 16 * MM, H * 0.5 - 24 * MM), (L, 38 * MM, 48 * MM), bolster_recipe, bevel=9.0 * MM, segs=3)
    # Rubber window scraper weatherstrip along very top.
    pb.box((0, 6 * MM, H * 0.5 + 4 * MM), (L - 12 * MM, 18 * MM, 10 * MM), "rubber:#1b1d21", bevel=1.5 * MM, segs=1)

    # Middle pleated patterned cloth insert panel with bright chrome upper & lower accent strips.
    pb.box((0, 21 * MM, 55 * MM), (L - 70 * MM, 10 * MM, 175 * MM), insert_recipe, bevel=3.5 * MM)
    pb.box((0, 25 * MM, 146 * MM), (L - 60 * MM, 6 * MM, 10 * MM), "metal_chrome:#d0d6dc,0.12", bevel=1.2 * MM, segs=1)
    pb.box((0, 24.5 * MM, -33 * MM), (L - 68 * MM, 5 * MM, 6 * MM), "metal_chrome:#c8ced4,0.14", bevel=0.8 * MM, segs=1)
    if not pb.is_light:
        for k in range(3):
            stripe_rec = "cloth_seat:#4c3e33,0.40" if k == 1 else "cloth_seat:#8c7965,0.35"
            pb.box((0, 26.2 * MM, 18 * MM + k * 36 * MM), (L - 86 * MM, 2.2 * MM, 12.0 * MM), stripe_rec, bevel=0.5 * MM, segs=1)

    # Padded angled armrest + integrated pull grip handle in warm saddle vinyl.
    pb.box((s * 40 * MM, 48 * MM, -24 * MM), (540 * MM, 68 * MM, 62 * MM), armrest_recipe, bevel=12.0 * MM, segs=3)
    # Pull-cup recess in armrest.
    pb.box((s * 120 * MM, 62 * MM, -8 * MM), (145 * MM, 34 * MM, 26 * MM), "plastic_hard:#202328", bevel=2.5 * MM, segs=1)

    # Recessed inner chrome door-release latch forward of armrest.
    lx = s * 285 * MM
    pb.box((lx, 24 * MM, 82 * MM), (125 * MM, 14 * MM, 68 * MM), "plastic_hard:#202328", bevel=2.5 * MM)
    pb.box((lx - s * 10 * MM, 34 * MM, 82 * MM), (88 * MM, 10 * MM, 24 * MM), "metal_chrome", bevel=2.2 * MM)

    # Manual window crank handle (forward-lower area) with offset spinning black knob.
    cx, cz = s * 210 * MM, -65 * MM
    pb.cyl((cx, 20 * MM, cz), (cx, 38 * MM, cz), 15 * MM, 12 * MM, segs=16, recipe="plastic_hard:#262a30", bevel=1.5 * MM)
    pb.box((cx - s * 46 * MM, 40 * MM, cz - 14 * MM), (102 * MM, 9 * MM, 16 * MM), "metal_chrome", bevel=2.0 * MM, rot=Matrix.Rotation(math.radians(s * 16), 4, "Y"))
    pb.cyl((cx - s * 92 * MM, 42 * MM, cz - 28 * MM), (cx - s * 92 * MM, 74 * MM, cz - 28 * MM), 11 * MM, 13 * MM, segs=16, recipe="plastic_hard:#24282d,0.35", bevel=2.2 * MM)

    # Lower door map pocket (warm darker tan) + round front speaker grille.
    pb.box((-s * 85 * MM, 34 * MM, -165 * MM), (430 * MM, 36 * MM, 130 * MM), "plastic_hard:#6c5c4c,0.38", bevel=4.5 * MM)
    sp_x = s * 320 * MM
    pb.ring_bezel((sp_x, 20 * MM, -162 * MM), 56 * MM, 68 * MM, 20 * MM, 28 * MM, segs=24, recipe="plastic_hard:#262a30", chamfer=1.8 * MM)
    pb.cyl((sp_x, 21 * MM, -162 * MM), (sp_x, 26 * MM, -162 * MM), 58 * MM, 58 * MM, segs=22, recipe="cloth_seat:#1a1c20", bevel=0.3 * MM)

    # Top-rear vertical door lock pin.
    pb.cyl((-s * (L * 0.43), 24 * MM, H * 0.5 - 6 * MM), (-s * (L * 0.43), 24 * MM, H * 0.5 + 34 * MM), 4.5 * MM, 6.2 * MM, segs=12, recipe="plastic_hard:#222529", bevel=1.0 * MM)

    return [pb.build(name, collection=col)]


def air_vent(
    width_mm: float = 108.0,
    height_mm: float = 76.0,
    lod: str = "full",
    name: str = "air_vent",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Automotive dash HVAC air register with bevelled surround, pivoted vanes, satin thumb tab, and shutoff wheel."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    rim = 6.5 * MM
    pb = PartBuilder(lod)

    # Dark recess plenum.
    pb.box((0, -14 * MM, 0), (w - 6 * MM, 28 * MM, h - 6 * MM), "rubber:#131518", bevel=0.8 * MM, segs=1)
    # Bevelled outer frame.
    pb.box((0, 4 * MM, (h - rim) * 0.5), (w, 8 * MM, rim), "plastic_hard:#2a2e34,0.25", bevel=1.6 * MM)
    pb.box((0, 4 * MM, -(h - rim) * 0.5), (w, 8 * MM, rim), "plastic_hard:#2a2e34,0.25", bevel=1.6 * MM)
    pb.box(((w - rim) * 0.5, 4 * MM, 0), (rim, 8 * MM, h - rim), "plastic_hard:#2a2e34,0.25", bevel=1.6 * MM)
    pb.box((-(w - rim) * 0.5, 4 * MM, 0), (rim, 8 * MM, h - rim), "plastic_hard:#2a2e34,0.25", bevel=1.6 * MM)

    # Horizontal louvre blades.
    n_v = 5 if not pb.is_light else 4
    for i in range(n_v):
        z = -((h - 2 * rim) * 0.40) + (h - 2 * rim) * 0.80 * i / max(1, n_v - 1)
        pb.box((0, 2.0 * MM, z), (w - 2 * rim - 2 * MM, 11 * MM, 2.6 * MM), "plastic_hard:#34383f", bevel=0.5 * MM, segs=1)
    # Central directional slider tab with satin chrome cap.
    pb.box((0, 8.2 * MM, 0), (22 * MM, 5.5 * MM, 9.5 * MM), "plastic_hard:#23262b", bevel=1.0 * MM, segs=1)
    pb.box((0, 11.0 * MM, 0), (14 * MM, 1.5 * MM, 4.5 * MM), "metal_bare:#b0b6bc", bevel=0.3 * MM, segs=1)
    # Side shutoff thumbwheel.
    pb.cyl((w * 0.5 + 4 * MM, 1 * MM, 0), (w * 0.5 + 11 * MM, 1 * MM, 0), 12 * MM, 12 * MM, segs=14, recipe="rubber_grip:#222529", bevel=0.8 * MM)
    return [pb.build(name, collection=col)]


def radio_unit(
    width_mm: float = 188.0,
    height_mm: float = 68.0,
    face_recipe: str = "screen",
    lod: str = "full",
    name: str = "radio_unit",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """1990s 1.5-DIN truck AM/FM cassette stereo with twin knurled knobs, cassette slot, 6 preset buttons, and LCD screen."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)

    # Chassis & bevelled faceplate.
    pb.box((0, -40 * MM, 0), (w - 6 * MM, 80 * MM, h - 6 * MM), "metal_anodised:#2a2e34", bevel=1.5 * MM, segs=1)
    pb.box((0, 5 * MM, 0), (w, 10 * MM, h), "plastic_hard:#23262b,0.25", bevel=2.0 * MM)

    # Left volume/power & right tune dual-shaft rotary knobs.
    for sx in (-1, 1):
        kx = sx * (w * 0.5 - 24 * MM)
        pb.cyl((kx, 9 * MM, 2 * MM), (kx, 14 * MM, 2 * MM), 14.5 * MM, 13.5 * MM, segs=20, recipe="metal_anodised:#3a4046", bevel=1.0 * MM)
        pb.cyl((kx, 13 * MM, 2 * MM), (kx, 26 * MM, 2 * MM), 10.5 * MM, 9.8 * MM, segs=20, recipe="rubber_grip:#202327,0.35", bevel=1.4 * MM)
        pb.cyl((kx, 25.5 * MM, 2 * MM), (kx, 26.8 * MM, 2 * MM), 7.5 * MM, 7.2 * MM, segs=16, recipe="metal_chrome", bevel=0.4 * MM)

    # Cassette tape deck door + eject button on upper center.
    pb.box((0, 10.5 * MM, 14 * MM), (88 * MM, 3.0 * MM, 17 * MM), "plastic_hard:#191b1f", bevel=0.7 * MM, segs=1)
    pb.box((-54 * MM, 12.0 * MM, 14 * MM), (13 * MM, 4.5 * MM, 11 * MM), "plastic_hard:#363a42", bevel=0.8 * MM, segs=1)

    # Recessed digital frequency window frame (lower-left center).
    pb.box((16 * MM, 10.2 * MM, -4 * MM), (62 * MM, 2.5 * MM, 16 * MM), "rubber:#141618", bevel=0.4 * MM, segs=1)

    # 6 tactile preset push buttons across bottom edge.
    for i in range(6):
        bx = 44 * MM - i * 17.5 * MM
        pb.box((bx, 12.5 * MM, -22 * MM), (14.5 * MM, 5.0 * MM, 10.5 * MM), "plastic_hard:#30353b,0.3", bevel=1.0 * MM, segs=1)

    body = pb.build(name, collection=col)

    fb = PartBuilder(lod)
    fb.quad_screen((16 * MM, 11.6 * MM, -4 * MM), 56 * MM, 12 * MM, recipe=face_recipe)
    face = fb.build(f"{name}_face", collection=col, weighted=False)
    set_role(face, "screen_face", size_m=[56 * MM, 12 * MM])
    return [body, face]


def heater_controls(
    width_mm: float = 192.0,
    height_mm: float = 64.0,
    lod: str = "full",
    name: str = "heater_controls",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """1990s truck HVAC panel: bevelled surround, 3 tactile rotary/pointer dials (FAN, TEMP, MODE) with blue/red temperature arc."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)

    pb.box((0, 4 * MM, 0), (w, 8 * MM, h), "plastic_hard:#24282d,0.25", bevel=2.0 * MM)
    pb.box((0, 8.2 * MM, 0), (w - 10 * MM, 1.5 * MM, h - 10 * MM), "placard:#1d2024", bevel=0.5 * MM, segs=1)

    # Colour cues: blue cold arc & red warm arc around center TEMP knob.
    pb.box((14 * MM, 9.2 * MM, 18 * MM), (20 * MM, 1.0 * MM, 4.5 * MM), "paint_gloss:#2668b4", bevel=0.3 * MM, segs=1)
    pb.box((-14 * MM, 9.2 * MM, 18 * MM), (20 * MM, 1.0 * MM, 4.5 * MM), "paint_gloss:#c42820", bevel=0.3 * MM, segs=1)

    # Three rotary dials: FAN (+58 mm), TEMP (0 mm), MODE (-58 mm).
    for kx, ang_deg in ((58 * MM, -35.0), (0.0, 22.0), (-58 * MM, -15.0)):
        pb.cyl((kx, 8 * MM, -3 * MM), (kx, 21 * MM, -3 * MM), 16 * MM, 15 * MM, segs=20, recipe="plastic_hard:#2f343a,0.3", bevel=1.5 * MM)
        rot = Matrix.Rotation(math.radians(ang_deg), 4, "Y")
        pb.box((kx, 23 * MM, -3 * MM), (8.5 * MM, 12 * MM, 31 * MM), "plastic_hard:#363b42", bevel=1.8 * MM, rot=rot)
        mark = (rot @ Matrix.Translation((0, 29.2 * MM, 9 * MM))).translation + Vector((kx, 0, -3 * MM))
        pb.box(mark, (2.2 * MM, 1.2 * MM, 11 * MM), "lettering:#f0ece0", bevel=0.2 * MM, segs=1, rot=rot)

    return [pb.build(name, collection=col)]


def glove_box(
    width_mm: float = 400.0,
    height_mm: float = 200.0,
    recipe: str = "plastic_soft:#3c4046,0.3",
    lod: str = "full",
    name: str = "glove_box",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Passenger-side glove compartment door with 2 mm dark perimeter reveal, squeeze latch handle, and lock cylinder."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)

    # Dark recess perimeter gap frame.
    pb.box((0, -2 * MM, 0), (w + 5 * MM, 6 * MM, h + 5 * MM), "rubber:#141618", bevel=0.5 * MM, segs=1)
    # Contoured bevelled lid.
    pb.box((0, 8 * MM, 0), (w, 16 * MM, h), recipe, bevel=4.5 * MM, segs=3)
    # Recessed squeeze latch pocket at upper center-left (driver-reachable).
    lx = 62 * MM
    lz = h * 0.5 - 32 * MM
    pb.box((lx, 15 * MM, lz), (96 * MM, 6 * MM, 32 * MM), "plastic_hard:#202328", bevel=1.5 * MM, segs=1)
    pb.box((lx + 10 * MM, 19 * MM, lz), (56 * MM, 8 * MM, 22 * MM), "plastic_hard:#34383f,0.3", bevel=1.8 * MM)
    # Key lock cylinder beside latch.
    pb.cyl((lx - 28 * MM, 15 * MM, lz), (lx - 28 * MM, 21 * MM, lz), 7.5 * MM, 7.0 * MM, segs=14, recipe="metal_chrome", bevel=0.8 * MM)
    return [pb.build(name, collection=col)]


def cup_holder(
    cups: int = 2,
    with_cup: bool = True,
    lod: str = "full",
    name: str = "cup_holder",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Pull-out dash / console twin cup holder tray with optional removable insulated travel cup (separate node)."""
    col = collection or ensure_collection()
    w = (cups * 92.0 + 26.0) * MM
    d = 104.0 * MM
    pb = PartBuilder(lod)

    # Pull-out tray body.
    pb.box((0, d * 0.5, 0), (w, d, 24 * MM), "plastic_hard:#282c31,0.3", bevel=2.5 * MM)
    for i in range(cups):
        cx = ((cups - 1) * 0.5 - i) * 92.0 * MM
        # Cup well dark liner & outer retaining ring.
        pb.cyl((cx, d * 0.52, -14 * MM), (cx, d * 0.52, 10 * MM), 40 * MM, 42 * MM, segs=22, recipe="rubber:#181a1d", bevel=1.0 * MM)
        pb.cyl((cx, d * 0.52, -40 * MM), (cx, d * 0.52, -10 * MM), 36 * MM, 40 * MM, segs=20, recipe="plastic_hard:#222529", bevel=1.5 * MM)
    tray = pb.build(name, collection=col)
    objs = [tray]

    if with_cup:
        # Removable travel mug in the driver-side cup well (separate movable node!).
        cx = ((cups - 1) * 0.5) * 92.0 * MM
        cb = PartBuilder(lod)
        cb.cyl((0, 0, -34 * MM), (0, 0, 105 * MM), 33 * MM, 41 * MM, segs=24, recipe="metal_bare:#b4bac0,0.2", bevel=2.0 * MM)
        cb.cyl((0, 0, 22 * MM), (0, 0, 82 * MM), 38.5 * MM, 40.5 * MM, segs=24, recipe="rubber_grip:#26323e,0.3", bevel=1.2 * MM, cap0=False, cap1=False)
        cb.cyl((0, 0, 102 * MM), (0, 0, 122 * MM), 43 * MM, 41 * MM, segs=24, recipe="plastic_hard:#222529", bevel=2.2 * MM)
        cb.box((0, 22 * MM, 122 * MM), (18 * MM, 12 * MM, 5 * MM), "plastic_hard:#34383e", bevel=0.8 * MM, segs=1)
        cup_obj = cb.build(f"{name}_cup", collection=col, location=(cx, d * 0.52, 0.0))
        set_role(cup_obj, "cup", axis=[1.0, 0.0, 0.0], min_deg=-8.0, max_deg=8.0)
        objs.append(cup_obj)

    return objs


# ---- Cabin lived-in props (used in pickup & bush/rally interiors) ----


def two_way_radio(
    lod: str = "full",
    name: str = "two_way_radio",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Under-dash VHF / CB two-way transceiver with channel display, squelch/vol knobs, coiled cord, and PTT handset mic."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    # Metal transceiver box slung under dash.
    pb.box((0, -52 * MM, 0), (154 * MM, 128 * MM, 46 * MM), "paint_crinkle:#22252a,0.3", bevel=2.2 * MM)
    # Mounting U-bracket on top.
    pb.box((0, -45 * MM, 26 * MM), (166 * MM, 74 * MM, 6 * MM), "metal_anodised:#353a40", bevel=1.0 * MM, segs=1)
    # Front faceplate with speaker grille, knobs, and small amber channel readout.
    pb.box((0, 13 * MM, 0), (150 * MM, 6 * MM, 42 * MM), "plastic_hard:#282c32", bevel=1.2 * MM)
    for kx in (48 * MM, 24 * MM, -48 * MM):
        pb.cyl((kx, 16 * MM, 0), (kx, 28 * MM, 0), 8.0 * MM, 7.2 * MM, segs=14, recipe="plastic_hard:#202328", bevel=1.0 * MM)
    pb.box((-12 * MM, 16.5 * MM, 3 * MM), (32 * MM, 2 * MM, 14 * MM), "lamp:#d87a18", bevel=0.3 * MM, segs=1)

    # Helical coiled microphone cord hanging down & looping to clip-mounted PTT handset.
    coil_pts = []
    n_turns = 14 if not pb.is_light else 7
    steps = n_turns * 6
    for i in range(steps + 1):
        t = i / steps
        ang = t * n_turns * math.tau
        bx = 62 * MM - t * 145 * MM
        by = 22 * MM + math.sin(t * math.pi) * 28 * MM
        bz = -8 * MM - math.sin(t * math.pi) * 82 * MM + t * 24 * MM
        cr = 8.5 * MM
        coil_pts.append((bx, by + math.cos(ang) * cr, bz + math.sin(ang) * cr))
    pb.tube(coil_pts, 2.3 * MM, segs=6, recipe="rubber:#1b1d21")

    # PTT handset microphone resting in its hanger clip on the right side (-X).
    hx, hy, hz = -95 * MM, 30 * MM, 18 * MM
    pb.box((hx, hy, hz), (56 * MM, 32 * MM, 78 * MM), "plastic_hard:#23262b,0.35", bevel=6.0 * MM, segs=2)
    # PTT side thumb switch & grille dots.
    pb.box((hx + 28 * MM, hy + 2 * MM, hz + 6 * MM), (7 * MM, 16 * MM, 32 * MM), "rubber_grip:#34383f", bevel=1.5 * MM, segs=1)
    pb.box((hx, hy + 16.5 * MM, hz + 12 * MM), (34 * MM, 1.5 * MM, 30 * MM), "metal_anodised:#1a1c20", bevel=0.4 * MM, segs=1)
    return [pb.build(name, collection=col)]


def thermos(
    lod: str = "full",
    name: str = "thermos",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Classic insulated steel vacuum thermos flask (hammertone green/steel with cup lid and side carry handle)."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    # Resting horizontally or standing upright (upright along Z, origin at base).
    pb.cyl((0, 0, 0), (0, 0, 215 * MM), 46 * MM, 46 * MM, segs=24, recipe="paint_satin:#315442,0.3", bevel=3.5 * MM)
    pb.cyl((0, 0, 212 * MM), (0, 0, 245 * MM), 46 * MM, 34 * MM, segs=24, recipe="metal_bare:#b4bac0", bevel=2.0 * MM)
    # Screw-on stainless steel cup lid.
    pb.cyl((0, 0, 242 * MM), (0, 0, 302 * MM), 44 * MM, 42 * MM, segs=24, recipe="metal_bare:#b8bec4,0.2", bevel=3.5 * MM)
    # Black folding carry handle along side.
    pb.tube([(46 * MM, 0, 48 * MM), (74 * MM, 0, 62 * MM), (74 * MM, 0, 178 * MM), (46 * MM, 0, 192 * MM)], 6.5 * MM, segs=10, recipe="plastic_hard:#222529")
    return [pb.build(name, collection=col)]


def work_gloves(
    lod: str = "full",
    name: str = "work_gloves",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Pair of worn tan leather winter work gloves lying flat on the dash, one resting over the other, with canvas cuffs."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    def add_flat_glove(base: Vector, yaw_deg: float, pitch_deg: float, mirror_x: float) -> None:
        rot = (
            Matrix.Rotation(math.radians(yaw_deg), 4, "Z")
            @ Matrix.Rotation(math.radians(pitch_deg), 4, "X")
        )
        m = Matrix.Translation(base) @ rot

        def pt(x: float, y: float, z: float) -> Vector:
            return m @ Vector((x * mirror_x * MM, y * MM, z * MM))

        # Thin flattened work-glove palm loft (only 7-9 mm tall, crisp leather edges).
        palm_sections = [
            # (y_mm, half_w_mm, z_bot, z_top)
            (50.0, 44.0, 0.5, 8.5),   # wrist seam
            (18.0, 49.0, 0.5, 10.5),  # mid palm
            (-16.0, 48.0, 0.5, 9.8),  # upper palm
            (-42.0, 44.0, 0.5, 8.0),  # knuckle line
        ]
        rings = []
        for yv, hw, zb, zt in palm_sections:
            zm = 0.5 * (zb + zt)
            rings.append([
                pt(-hw, yv, zm),
                pt(-hw * 0.72, yv, zt),
                pt(0.0, yv, zt + 1.0),
                pt(hw * 0.72, yv, zt),
                pt(hw, yv, zm),
                pt(hw * 0.72, yv, zb),
                pt(0.0, yv, zb),
                pt(-hw * 0.72, yv, zb),
            ])
        pb.loft(rings, "skin_glove:#936438,0.52", closed_ring=True, cap0=True, cap1=True, smooth=True)

        # Flat safety-cuff canvas gauntlet at wrist (with dark hollow cuff opening at rear edge!).
        cuff_sections = [
            (48.0, 45.0, 0.5, 9.5),
            (74.0, 48.0, 0.5, 10.2),
            (104.0, 52.0, 0.5, 10.8),
        ]
        c_rings = []
        for yv, hw, zb, zt in cuff_sections:
            zm = 0.5 * (zb + zt)
            c_rings.append([
                pt(-hw, yv, zm),
                pt(-hw * 0.75, yv, zt),
                pt(0.0, yv, zt + 0.6),
                pt(hw * 0.75, yv, zt),
                pt(hw, yv, zm),
                pt(hw * 0.75, yv, zb),
                pt(0.0, yv, zb),
                pt(-hw * 0.75, yv, zb),
            ])
        pb.loft(c_rings, "cloth_seat:#4e545c,0.48", closed_ring=True, cap0=True, cap1=True, smooth=True)
        # Elastic wrist cinch strip + dark inner cuff shadow lip.
        pb.box(pt(0.0, 52.0, 5.2), (88 * MM, 7 * MM, 9.8 * MM), "leather:#6e4928,0.50", bevel=1.5 * MM, segs=1, rot=rot)
        pb.box(pt(0.0, 104.5, 5.5), (92 * MM, 2.5 * MM, 5.5 * MM), "rubber:#1a1c20", bevel=0.4 * MM, segs=1, rot=rot)

        # Four flat tapered fingers lying naturally on the dash (height 5-7 mm, flat oval profile).
        fingers = [
            (-32.0, 56.0, 8.8),  # pinky
            (-11.0, 68.0, 9.5),  # ring
            (11.0, 72.0, 9.8),   # middle
            (32.0, 62.0, 9.4),   # index
        ]
        for fx, flen, fw in fingers:
            f_rings = []
            for frac, w_k, h_k in ((0.0, 1.0, 7.6), (0.52, 0.90, 6.2), (0.88, 0.76, 4.8), (1.0, 0.36, 2.8)):
                yv = -39.0 - flen * frac
                r_w = fw * w_k
                zb = 0.6
                zt = zb + h_k
                zm = 0.5 * (zb + zt)
                f_rings.append([
                    pt(fx - r_w, yv, zm),
                    pt(fx - r_w * 0.55, yv, zt),
                    pt(fx + r_w * 0.55, yv, zt),
                    pt(fx + r_w, yv, zm),
                    pt(fx + r_w * 0.55, yv, zb),
                    pt(fx - r_w * 0.55, yv, zb),
                ])
            pb.loft(f_rings, "skin_glove:#8e6036,0.52", closed_ring=True, cap0=True, cap1=True, smooth=True)

        # Flat thumb tucked gently outboard beside index finger.
        t_rings = []
        for frac, tx, ty, tw, th in (
            (0.0, 42.0, 12.0, 11.0, 8.0),
            (0.50, 57.0, -14.0, 10.0, 6.4),
            (0.88, 63.0, -36.0, 8.2, 4.8),
            (1.0, 64.0, -43.0, 4.2, 2.8),
        ):
            zb = 0.6
            zt = zb + th
            zm = 0.5 * (zb + zt)
            t_rings.append([
                pt(tx - tw, ty, zm),
                pt(tx - tw * 0.5, ty, zt),
                pt(tx + tw * 0.5, ty, zt),
                pt(tx + tw, ty, zm),
                pt(tx + tw * 0.5, ty, zb),
                pt(tx - tw * 0.5, ty, zb),
            ])
        pb.loft(t_rings, "skin_glove:#825630,0.52", closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Bottom left glove resting flat on dash; top right glove draped gently across its palm.
    add_flat_glove(Vector((0.0, 0.0, 0.0)), yaw_deg=18.0, pitch_deg=0.0, mirror_x=1.0)
    add_flat_glove(Vector((-36 * MM, 10 * MM, 10.2 * MM)), yaw_deg=-22.0, pitch_deg=1.8, mirror_x=-1.0)
    return [pb.build(name, collection=col)]


def hanging_charm(
    lod: str = "full",
    name: str = "hanging_charm",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Small wooden spruce/compass cabin tag hanging on a thin cord from the rearview mirror stem.

    Origin at the top cord loop `(0, 0, 0)`; swings around local Y (glTF Z roll) and X (pitch).
    """
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    # Thin braided hanging cord from mirror stalk down to tag eyelet.
    pb.cyl((0, 0, 0), (0, 0, -56 * MM), 0.9 * MM, 0.9 * MM, segs=8, recipe="webbing:#8a7d65,0.3")
    # Small brass grommet ring at top of wooden tag.
    pb.cyl((0, -2.5 * MM, -58 * MM), (0, 2.5 * MM, -58 * MM), 3.6 * MM, 3.6 * MM, segs=12, recipe="metal_bare:#b4985a,0.25", bevel=0.4 * MM)
    # Stylized Alaska spruce-tree silhouette carved in warm cedar wood (thin 4 mm flat tag).
    tree_pts = [
        (0.0, -58 * MM),
        (-13 * MM, -76 * MM), (-7 * MM, -76 * MM),
        (-18 * MM, -94 * MM), (-10 * MM, -94 * MM),
        (-22 * MM, -112 * MM), (-4.5 * MM, -112 * MM),
        (-4.5 * MM, -121 * MM), (4.5 * MM, -121 * MM),
        (4.5 * MM, -112 * MM), (22 * MM, -112 * MM),
        (10 * MM, -94 * MM), (18 * MM, -94 * MM),
        (7 * MM, -76 * MM), (13 * MM, -76 * MM),
    ]
    pb.prism_xz(tree_pts, -2.2 * MM, 2.2 * MM, "wood:#4c6848,0.32", bevel=0.8 * MM, segs=1)
    o = pb.build(name, collection=col)
    set_role(o, "hanging", axis=[0.0, 0.0, 1.0], min_deg=-24.0, max_deg=24.0, axis2=[1.0, 0.0, 0.0], min2_deg=-18.0, max2_deg=18.0)
    return [o]


def folded_map(
    lod: str = "full",
    name: str = "folded_map",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Dog-eared folded Alaska road map resting on dash or seat."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    # Three slightly offset folded paper leaves with a dog-eared turned corner.
    pb.box((0, 0, 2.0 * MM), (116 * MM, 215 * MM, 3.2 * MM), "decal:#dfd8c4,0.3", bevel=0.6 * MM, segs=1)
    pb.box((2 * MM, -2 * MM, 5.2 * MM), (114 * MM, 212 * MM, 2.4 * MM), "decal:#d6ceb8,0.35", bevel=0.5 * MM, segs=1, rot=Matrix.Rotation(math.radians(2.2), 4, "Z"))
    # Printed cover banner & highway blue/red fold lines.
    pb.box((2 * MM, -58 * MM, 6.7 * MM), (98 * MM, 44 * MM, 0.8 * MM), "paint_satin:#2c5678", bevel=0.2 * MM, segs=1, rot=Matrix.Rotation(math.radians(2.2), 4, "Z"))
    pb.box((2 * MM, 22 * MM, 6.7 * MM), (96 * MM, 86 * MM, 0.6 * MM), "decal:#c8d0be", bevel=0.2 * MM, segs=1, rot=Matrix.Rotation(math.radians(2.2), 4, "Z"))
    # Dog-eared folded corner lifted up slightly.
    pb.box((42 * MM, -90 * MM, 9.2 * MM), (26 * MM, 26 * MM, 1.4 * MM), "decal:#ece6d6", bevel=0.3 * MM, segs=1, rot=Matrix.Rotation(math.radians(-16), 4, "X") @ Matrix.Rotation(math.radians(40), 4, "Z"))
    return [pb.build(name, collection=col)]


def rubber_floor_mat(
    width_mm: float = 470.0,
    length_mm: float = 540.0,
    lod: str = "full",
    name: str = "rubber_floor_mat",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Deep-ribbed heavy rubber winter floor mat with raised snow-catch rim and grit/slush residue."""
    col = collection or ensure_collection()
    w, L = width_mm * MM, length_mm * MM
    pb = PartBuilder(lod)
    pb.box((0, 0, 5 * MM), (w, L, 10 * MM), "rubber:#222428,0.45", bevel=3.0 * MM)
    # Raised perimeter tray lip to hold snowmelt.
    for sx in (-1, 1):
        pb.box((sx * (w * 0.5 - 7 * MM), 0, 14 * MM), (14 * MM, L - 6 * MM, 16 * MM), "rubber:#24272b", bevel=3.0 * MM)
    for sy in (-1, 1):
        pb.box((0, sy * (L * 0.5 - 7 * MM), 14 * MM), (w - 6 * MM, 14 * MM, 16 * MM), "rubber:#24272b", bevel=3.0 * MM)
    # Deep transverse traction ribs.
    n_ribs = 8 if not pb.is_light else 4
    for i in range(n_ribs):
        y = -(L * 0.38) + (L * 0.76) * i / max(1, n_ribs - 1)
        pb.box((0, y, 12 * MM), (w - 42 * MM, 10 * MM, 7 * MM), "rubber_grip:#282b30,0.5", bevel=1.5 * MM, segs=1)
    # Subtle wet slush / salt-grit patch in heel pocket.
    pb.box((15 * MM, 65 * MM, 10.6 * MM), (195 * MM, 165 * MM, 1.5 * MM), "paint_gloss:#525860,0.55", bevel=0.5 * MM, segs=1)
    return [pb.build(name, collection=col)]


def wiper_arm(
    arm_mm: float = 440.0,
    blade_mm: float = 460.0,
    lod: str = "full",
    name: str = "wiper_arm",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Windscreen wiper arm and rubber blade pivoting at spindle `(0, 0, 0)`."""
    col = collection or ensure_collection()
    L = arm_mm * MM
    B = blade_mm * MM
    pb = PartBuilder(lod)
    pb.cyl((0, -14 * MM, 0), (0, 12 * MM, 0), 13 * MM, 11 * MM, segs=14, recipe="metal_anodised:#24272c", bevel=1.5 * MM)
    pb.tube([(0, 8 * MM, 0), (L * 0.55, 16 * MM, 18 * MM), (L, 12 * MM, 34 * MM)], [6.5 * MM, 4.5 * MM, 4.0 * MM], segs=8, recipe="metal_anodised:#26292e")
    # Blade spine & rubber squeegee centred at tip.
    pb.box((L, 8 * MM, 34 * MM), (B, 9 * MM, 8 * MM), "metal_anodised:#23262b", bevel=1.2 * MM, segs=1)
    pb.box((L, 2 * MM, 34 * MM), (B, 7 * MM, 3.5 * MM), "rubber:#181a1d", bevel=0.5 * MM, segs=1)
    o = pb.build(name, collection=col)
    set_role(o, "wiper", axis=[0.0, 0.0, 1.0], min_deg=0.0, max_deg=82.0)
    return [o]
