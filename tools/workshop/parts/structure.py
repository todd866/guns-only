"""Structural and cabin fitting shelf parts: plates, vents, handles, fasteners, tubes, seams, hoses, looms, belts.

All dimensions in true millimetres (`MM`). Mounting plane is Y = 0; fronts face +Y.
"""

from __future__ import annotations

import math
from typing import Sequence

import bpy
from mathutils import Matrix, Vector

from .common import MM, PartBuilder, ensure_collection


def rail_plate(
    width_mm: float = 146.0,
    height_mm: float = 95.0,
    fasteners: int = 4,
    recipe: str = "paint_satin:#5b6166,0.25",
    lod: str = "full",
    name: str = "rail_plate",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Standard 146 mm console plate mounted on DZUS side rails with 1.5 mm dark perimeter gap and quarter-turn fasteners."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)

    # Underlying mounting rails along left/right edges (+X / -X) and dark 1.6 mm gap reveal.
    pb.box((0, -2.5 * MM, 0), (w + 3.2 * MM, 3.0 * MM, h + 3.2 * MM), "rubber:#141619", bevel=0.3 * MM, segs=1)
    for sx in (-1, 1):
        pb.box((sx * (w * 0.5 - 7.0 * MM), -5.0 * MM, 0), (14.0 * MM, 5.0 * MM, h + 8.0 * MM), "metal_anodised:#3a4046", bevel=0.8 * MM, segs=1)

    # Main bevelled face plate.
    pb.box((0, 1.8 * MM, 0), (w, 3.6 * MM, h), recipe, bevel=1.2 * MM)

    # Quarter-turn DZUS fasteners (slotted dome heads with grommet washers).
    n_per_side = max(2, fasteners // 2)
    for sx in (-1, 1):
        fx = sx * (w * 0.5 - 7.5 * MM)
        for i in range(n_per_side):
            t = 0.0 if n_per_side == 1 else (i / (n_per_side - 1) - 0.5) * 2.0
            fz = t * (h * 0.5 - 10.0 * MM)
            pb.cyl((fx, 3.5 * MM, fz), (fx, 4.2 * MM, fz), 5.4 * MM, 5.2 * MM, segs=14, recipe="metal_anodised:#30353b", bevel=0.2 * MM)
            pb.cyl((fx, 4.1 * MM, fz), (fx, 5.8 * MM, fz), 4.2 * MM, 3.6 * MM, segs=14, recipe="metal_bare:#9ca2a8", bevel=0.6 * MM)
            if not pb.is_light:
                pb.box((fx, 5.8 * MM, fz), (5.2 * MM, 0.8 * MM, 1.1 * MM), "rubber:#181a1d", bevel=0.1 * MM, segs=1)

    return [pb.build(name, collection=col)]


def blank_plate(
    width_mm: float = 146.0,
    height_mm: float = 46.0,
    recipe: str = "paint_satin:#50565c,0.3",
    lod: str = "full",
    name: str = "blank_plate",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Bevelled blank cover plate with dark reveal and four corner screws."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)
    pb.box((0, -1.0 * MM, 0), (w + 3.0 * MM, 2.0 * MM, h + 3.0 * MM), "rubber:#15171a", bevel=0.2 * MM, segs=1)
    pb.box((0, 1.6 * MM, 0), (w, 3.2 * MM, h), recipe, bevel=1.2 * MM)
    for sx in (-1, 1):
        for sz in (-1, 1):
            pb.screw_head((sx * (w * 0.5 - 7.0 * MM), 3.2 * MM, sz * (h * 0.5 - 7.0 * MM)), 2.8 * MM, 1.4 * MM, "metal_bare")
    return [pb.build(name, collection=col)]


def vent_grille(
    width_mm: float = 112.0,
    height_mm: float = 64.0,
    slats: int = 7,
    recipe: str = "plastic_hard:#2c3036,0.2",
    lod: str = "full",
    name: str = "vent_grille",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Recessed vent grille with bevelled surround, dark plenum backing, and angled slats."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    rim = 6.0 * MM
    pb = PartBuilder(lod)
    # Dark backing box.
    pb.box((0, -6.0 * MM, 0), (w - 4.0 * MM, 12.0 * MM, h - 4.0 * MM), "rubber:#131518", bevel=0.5 * MM, segs=1)
    # Outer bevelled frame.
    pb.box((0, 3.0 * MM, (h - rim) * 0.5), (w, 6.0 * MM, rim), recipe, bevel=1.3 * MM)
    pb.box((0, 3.0 * MM, -(h - rim) * 0.5), (w, 6.0 * MM, rim), recipe, bevel=1.3 * MM)
    pb.box(((w - rim) * 0.5, 3.0 * MM, 0), (rim, 6.0 * MM, h - rim), recipe, bevel=1.3 * MM)
    pb.box((-(w - rim) * 0.5, 3.0 * MM, 0), (rim, 6.0 * MM, h - rim), recipe, bevel=1.3 * MM)

    n_slats = slats if not pb.is_light else max(4, slats // 2 + 1)
    rot = Matrix.Rotation(math.radians(-18.0), 4, "X")
    for i in range(n_slats):
        z = -((h - 2.0 * rim) * 0.44) + (h - 2.0 * rim) * 0.88 * i / max(1, n_slats - 1)
        pb.box((0, 1.8 * MM, z), (w - 2.0 * rim, 8.5 * MM, 2.2 * MM), recipe, bevel=0.5 * MM, segs=1, rot=rot)
    return [pb.build(name, collection=col)]


def louvre(
    width_mm: float = 128.0,
    height_mm: float = 48.0,
    slots: int = 6,
    recipe: str = "paint_satin:#52585e,0.3",
    lod: str = "full",
    name: str = "louvre",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Stamped sheet-metal louvre panel (defroster / equipment bay vent) with raised hoods."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)
    pb.box((0, 1.0 * MM, 0), (w, 2.0 * MM, h), recipe, bevel=0.8 * MM)
    n = slots if not pb.is_light else max(3, slots // 2)
    dx = (w - 22.0 * MM) / max(1, n)
    rot = Matrix.Rotation(math.radians(22.0), 4, "Z")
    for i in range(n):
        cx = -(w - 22.0 * MM) * 0.5 + (i + 0.5) * dx
        pb.box((cx - 1.5 * MM, 2.0 * MM, 0), (dx * 0.32, 1.2 * MM, h - 14.0 * MM), "rubber:#141618", bevel=0.2 * MM, segs=1)
        pb.box((cx + 1.0 * MM, 3.6 * MM, 0), (dx * 0.56, 4.4 * MM, h - 12.0 * MM), recipe, bevel=1.0 * MM, segs=1, rot=rot)
    return [pb.build(name, collection=col)]


def grab_handle(
    length_mm: float = 215.0,
    style: str = "pillar",
    recipe: str = "plastic_soft:#363a40,0.35",
    lod: str = "full",
    name: str = "grab_handle",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Moulded A-pillar / dash / roof grab handle with sculpted grip and bolted end caps."""
    col = collection or ensure_collection()
    L = length_mm * MM
    pb = PartBuilder(lod)

    # Swept ergonomic handle arch along Z (vertical for A-pillar; rotate 90° for dash/roof).
    pts = [
        (0, 0.0, -L * 0.46),
        (0, 18.0 * MM, -L * 0.40),
        (0, 38.0 * MM, -L * 0.28),
        (0, 42.0 * MM, 0.0),
        (0, 38.0 * MM, L * 0.28),
        (0, 18.0 * MM, L * 0.40),
        (0, 0.0, L * 0.46),
    ]
    rads = [10.0 * MM, 11.0 * MM, 12.5 * MM, 13.5 * MM, 12.5 * MM, 11.0 * MM, 10.0 * MM]
    pb.tube(pts, rads, segs=16, recipe=recipe)

    # Mounting end caps with recessed screw covers.
    for sz in (-1, 1):
        pb.box((0, 7.0 * MM, sz * L * 0.47), (26.0 * MM, 14.0 * MM, 32.0 * MM), "plastic_hard:#2c3035", bevel=2.8 * MM)
        pb.screw_head((0, 14.0 * MM, sz * L * 0.47), 4.0 * MM, 1.5 * MM, "metal_bare")
    return [pb.build(name, collection=col)]


def hinge(
    length_mm: float = 64.0,
    width_mm: float = 36.0,
    recipe: str = "metal_bare:#8e949a,0.3",
    lod: str = "full",
    name: str = "hinge",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Knuckle-pin strap hinge with alternating barrels, hinge pin, and countersunk screws."""
    col = collection or ensure_collection()
    L, w = length_mm * MM, width_mm * MM
    pb = PartBuilder(lod)

    # Two leaves flanking the central knuckle line.
    for sx in (-1, 1):
        pb.box((sx * (w * 0.28 + 2.5 * MM), 1.5 * MM, 0), (w * 0.48, 3.0 * MM, L), recipe, bevel=0.7 * MM)
        for sz in (-0.32, 0.0, 0.32):
            pb.screw_head((sx * (w * 0.30 + 2.5 * MM), 3.0 * MM, sz * L), 2.8 * MM, 1.1 * MM, "metal_anodised:#50565c")

    # Alternating knuckle barrels along Z + internal pin.
    pb.cyl((0, 3.6 * MM, -L * 0.52), (0, 3.6 * MM, L * 0.52), 2.4 * MM, 2.4 * MM, segs=10, recipe="metal_chrome", bevel=0.5 * MM)
    n_kn = 5 if not pb.is_light else 3
    seg_l = L / n_kn
    for i in range(n_kn):
        z0 = -L * 0.5 + i * seg_l + 0.5 * MM
        z1 = z0 + seg_l - 1.0 * MM
        pb.cyl((0, 3.6 * MM, z0), (0, 3.6 * MM, z1), 4.4 * MM, 4.4 * MM, segs=14, recipe=recipe, bevel=0.6 * MM)
    return [pb.build(name, collection=col)]


def rivet_row(
    length_mm: float = 200.0,
    spacing_mm: float = 22.0,
    diameter_mm: float = 4.0,
    recipe: str = "metal_bare:#a0a6ac,0.2",
    lod: str = "full",
    name: str = "rivet_row",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Row of domed universal-head rivets along X on a panel skin."""
    col = collection or ensure_collection()
    L = length_mm * MM
    sp = max(6.0, spacing_mm) * MM
    r = (diameter_mm * 0.5) * MM
    n = max(2, int(L / sp) + 1)
    if lod == "light":
        n = max(2, (n + 1) // 2)
    pb = PartBuilder(lod)
    for i in range(n):
        x = -L * 0.5 + L * i / max(1, n - 1)
        pb.sphere((x, 0.2 * MM, 0), r, recipe, segs_u=10, segs_v=6, scale=(1.0, 0.55, 1.0))
    return [pb.build(name, collection=col)]


def screw(
    diameter_mm: float = 6.0,
    head: str = "phillips",
    recipe: str = "metal_bare:#9aa0a6,0.2",
    lod: str = "full",
    name: str = "screw",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Single fastener (pan-head Phillips or hex-socket bolt) with washer."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    pb = PartBuilder(lod)
    pb.cyl((0, 0, 0), (0, 0.8 * MM, 0), r * 1.45, r * 1.45, segs=16, recipe="metal_anodised:#60666c", bevel=0.2 * MM)
    if head == "hex":
        pb.hex_nut((0, 0.8 * MM, 0), diameter_mm * 1.15 * MM, r * 1.1, recipe=recipe)
    else:
        pb.screw_head((0, 0.8 * MM, 0), r, r * 0.65, recipe=recipe)
    return [pb.build(name, collection=col)]


def bracket(
    width_mm: float = 48.0,
    height_mm: float = 52.0,
    depth_mm: float = 42.0,
    recipe: str = "metal_anodised:#454c54,0.35",
    lod: str = "full",
    name: str = "bracket",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Stamped L-bracket with twin gusset webs and mounting fasteners."""
    col = collection or ensure_collection()
    w, h, d = width_mm * MM, height_mm * MM, depth_mm * MM
    t = 3.2 * MM
    pb = PartBuilder(lod)
    # Back flange on Y=0 and bottom shelf projecting +Y.
    pb.box((0, t * 0.5, 0), (w, t, h), recipe, bevel=0.8 * MM)
    pb.box((0, d * 0.5, -h * 0.5 + t * 0.5), (w, d, t), recipe, bevel=0.8 * MM)
    # Side triangular gussets.
    for sx in (-1, 1):
        gx = sx * (w * 0.5 - t * 0.6)
        pb.box((gx, d * 0.36, -h * 0.14), (t * 0.85, d * 0.68, h * 0.64), recipe, bevel=0.7 * MM, segs=1)
    # Mounting bolts on back flange.
    for sx in (-1, 1):
        pb.screw_head((sx * w * 0.28, t, h * 0.26), 2.8 * MM, 1.5 * MM, "metal_bare")
    return [pb.build(name, collection=col)]


def tube_joint(
    length_mm: float = 280.0,
    radius_mm: float = 17.0,
    branch_angle_deg: float = 58.0,
    recipe: str = "paint_satin:#4a5058,0.3",
    lod: str = "full",
    name: str = "tube_joint",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Welded structural / roll-cage tube intersection with weld bead collar and corner gusset plate."""
    col = collection or ensure_collection()
    L = length_mm * MM
    r = radius_mm * MM
    ang = math.radians(branch_angle_deg)
    pb = PartBuilder(lod)

    # Main vertical tube along Z.
    pb.cyl((0, 0, -L * 0.5), (0, 0, L * 0.5), r, r, segs=20, recipe=recipe, bevel=1.0 * MM)
    # Branched tube departing toward +X, +Z.
    bx = math.sin(ang) * L * 0.55
    bz = math.cos(ang) * L * 0.55
    pb.cyl((0, 0, 0), (bx, 0, bz), r * 0.94, r * 0.94, segs=18, recipe=recipe, bevel=1.0 * MM)
    # Weld collar around intersection.
    pb.torus((0, 0, r * 0.3), r * 1.02, 2.6 * MM, seg_u=18, seg_v=8, recipe="metal_bare:#7a8086", axis="Z")
    # Welded triangular corner gusset plate with lightening hole boss.
    g_pts = [
        (r * 0.65, r * 0.8),
        (r * 0.65, L * 0.34),
        (bx * 0.68, bz * 0.68),
    ]
    pb.prism_xz(g_pts, -2.5 * MM, 2.5 * MM, recipe, bevel=0.8 * MM)
    return [pb.build(name, collection=col)]


def stitched_edge(
    length_mm: float = 260.0,
    pitch_mm: float = 8.0,
    leather_recipe: str = "vinyl_coaming:#363a40,0.25",
    thread_recipe: str = "lettering:#b8b09c",
    lod: str = "full",
    name: str = "stitched_edge",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """French-stitched glare-shield / dash-pad edge fold with twin rows of angled thread stitches."""
    col = collection or ensure_collection()
    L = length_mm * MM
    pb = PartBuilder(lod)

    # Twin rolled leather/vinyl bolsters meeting at a dark recessed seam.
    pb.box((0, 6.0 * MM, 9.5 * MM), (L, 14.0 * MM, 17.0 * MM), leather_recipe, bevel=3.5 * MM, segs=3)
    pb.box((0, 6.0 * MM, -9.5 * MM), (L, 14.0 * MM, 17.0 * MM), leather_recipe, bevel=3.5 * MM, segs=3)
    pb.box((0, 8.5 * MM, 0.0), (L - 2.0 * MM, 4.0 * MM, 2.2 * MM), "rubber:#17191c", bevel=0.3 * MM, segs=1)

    if not pb.is_light:
        pitch = max(5.0, pitch_mm) * MM
        n = max(4, int((L - 12.0 * MM) / pitch))
        for i in range(n):
            x = -(L - 14.0 * MM) * 0.5 + (L - 14.0 * MM) * i / max(1, n - 1)
            for sz in (-4.8 * MM, 4.8 * MM):
                pb.box((x, 13.1 * MM, sz), (pitch * 0.56, 1.0 * MM, 1.0 * MM), thread_recipe, bevel=0.25 * MM, segs=1)
    return [pb.build(name, collection=col)]


def panel_seam(
    length_mm: float = 260.0,
    gap_mm: float = 1.8,
    depth_mm: float = 4.0,
    recipe: str = "plastic_soft:#3c4046,0.25",
    lod: str = "full",
    name: str = "panel_seam",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Two bevelled panel edges separated by a crisp 1.8 mm dark shadow seam."""
    col = collection or ensure_collection()
    L = length_mm * MM
    gap = gap_mm * MM
    d = depth_mm * MM
    pb = PartBuilder(lod)
    pb.box((0, 0.5 * d, 0), (L, d, gap + 6.0 * MM), "rubber:#121417", bevel=0.2 * MM, segs=1)
    for sz in (-1, 1):
        pb.box((0, d, sz * (gap * 0.5 + 14.0 * MM)), (L, d * 1.4, 28.0 * MM), recipe, bevel=1.6 * MM)
    return [pb.build(name, collection=col)]


def hose_clamp(
    points: Sequence[Sequence[float]] | None = None,
    radius_mm: float = 14.0,
    clamps: int = 2,
    recipe: str = "hose:#26292e,0.35",
    lod: str = "full",
    name: str = "hose_clamp",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Flexible rubber / defroster hose with stainless worm-drive hose clamps."""
    col = collection or ensure_collection()
    r = radius_mm * MM
    if points is None:
        points = [
            (-115 * MM, 18 * MM, -16 * MM),
            (-55 * MM, 28 * MM, 8 * MM),
            (0.0, 32 * MM, 16 * MM),
            (60 * MM, 26 * MM, 4 * MM),
            (115 * MM, 16 * MM, -14 * MM),
        ]
    pb = PartBuilder(lod)
    pb.tube(points, r, segs=16, recipe=recipe)

    # Stainless band clamps near the two ends.
    clamp_indices = [0, len(points) - 2] if clamps >= 2 else [len(points) // 2]
    for idx in clamp_indices[:clamps]:
        p0, p1 = Vector(points[idx]), Vector(points[min(len(points) - 1, idx + 1)])
        mid = p0.lerp(p1, 0.35 if idx == 0 else 0.65)
        tan = (p1 - p0).normalized()
        c0 = mid - tan * 5.0 * MM
        c1 = mid + tan * 5.0 * MM
        pb.cyl(c0, c1, r + 1.8 * MM, r + 1.8 * MM, segs=16, recipe="metal_chrome", bevel=0.4 * MM)
        # Worm-drive screw housing sitting on top of clamp.
        pb.box((mid.x, mid.y + r + 3.5 * MM, mid.z), (8.0 * MM, 6.5 * MM, 11.0 * MM), "metal_bare", bevel=0.8 * MM, segs=1)
    return [pb.build(name, collection=col)]


def wire_loom(
    points: Sequence[Sequence[float]] | None = None,
    radius_mm: float = 7.0,
    ties: int = 4,
    lod: str = "full",
    name: str = "wire_loom",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Bundled multi-colour wire harness with black cable ties / P-clamps."""
    col = collection or ensure_collection()
    r = radius_mm * MM
    if points is None:
        points = [
            (-110 * MM, 12 * MM, -10 * MM),
            (-50 * MM, 18 * MM, 12 * MM),
            (10 * MM, 20 * MM, 14 * MM),
            (65 * MM, 16 * MM, 2 * MM),
            (110 * MM, 12 * MM, -12 * MM),
        ]
    pb = PartBuilder(lod)
    if pb.is_light:
        pb.tube(points, r, segs=8, recipe="wire:#2c3b4d")
    else:
        wire_cols = ["wire:#a63028", "wire:#2f5c8a", "wire:#c8a428", "wire:#2d3035", "wire:#d4d0c4"]
        strand_r = r * 0.46
        for i, wrec in enumerate(wire_cols):
            ang = math.tau * i / len(wire_cols)
            off = Vector((0.0, math.cos(ang) * r * 0.48, math.sin(ang) * r * 0.48))
            s_pts = [Vector(p) + off for p in points]
            pb.tube(s_pts, strand_r, segs=8, recipe=wrec)

    # Cable ties spaced along the loom.
    pts_v = [Vector(p) for p in points]
    for k in range(ties):
        u = (k + 0.5) / max(1, ties)
        fidx = u * (len(pts_v) - 1)
        i0 = min(len(pts_v) - 2, int(fidx))
        frac = fidx - i0
        mid = pts_v[i0].lerp(pts_v[i0 + 1], frac)
        tan = (pts_v[i0 + 1] - pts_v[i0]).normalized()
        pb.cyl(mid - tan * 2.2 * MM, mid + tan * 2.2 * MM, r + 1.4 * MM, r + 1.4 * MM, segs=12, recipe="plastic_hard:#1d2024", bevel=0.3 * MM)
    return [pb.build(name, collection=col)]


def speaker_grille(
    diameter_mm: float = 132.0,
    shape: str = "round",
    recipe: str = "plastic_hard:#2d3137,0.3",
    lod: str = "full",
    name: str = "speaker_grille",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Door or dash speaker grille with bevelled bezel, dark acoustic cloth, and slotted ribs."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    pb = PartBuilder(lod)
    if shape == "rect":
        w, h = diameter_mm * MM, diameter_mm * 0.65 * MM
        pb.box((0, 2.0 * MM, 0), (w, 4.0 * MM, h), recipe, bevel=1.5 * MM)
        pb.box((0, 3.8 * MM, 0), (w - 10.0 * MM, 1.0 * MM, h - 10.0 * MM), "cloth_seat:#1a1c20", bevel=0.2 * MM, segs=1)
        n = 9 if not pb.is_light else 5
        for i in range(n):
            z = -(h - 16.0 * MM) * 0.5 + (h - 16.0 * MM) * i / max(1, n - 1)
            pb.box((0, 4.8 * MM, z), (w - 10.0 * MM, 1.8 * MM, 2.0 * MM), recipe, bevel=0.4 * MM, segs=1)
    else:
        pb.ring_bezel((0, 0, 0), r * 0.86, r, 0.0, 6.0 * MM, segs=32, recipe=recipe, chamfer=1.6 * MM)
        pb.cyl((0, 0.5 * MM, 0), (0, 3.6 * MM, 0), r * 0.88, r * 0.88, segs=28, recipe="cloth_seat:#1a1c20", bevel=0.2 * MM)
        n = 9 if not pb.is_light else 5
        for i in range(n):
            t = -0.78 + 1.56 * i / max(1, n - 1)
            z = t * r * 0.85
            chord = 2.0 * math.sqrt(max(0.0, (r * 0.88) ** 2 - z * z))
            if chord > 12.0 * MM:
                pb.box((0, 4.8 * MM, z), (chord, 2.2 * MM, 2.2 * MM), recipe, bevel=0.4 * MM, segs=1)
    return [pb.build(name, collection=col)]


def map_pocket(
    width_mm: float = 340.0,
    height_mm: float = 140.0,
    depth_mm: float = 46.0,
    recipe: str = "plastic_soft:#363a40,0.35",
    lod: str = "full",
    name: str = "map_pocket",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Moulded door / cockpit side map pocket with rolled top lip and dark interior cavity."""
    col = collection or ensure_collection()
    w, h, d = width_mm * MM, height_mm * MM, depth_mm * MM
    wall = 5.0 * MM
    pb = PartBuilder(lod)
    # Dark recess back.
    pb.box((0, 1.5 * MM, 0), (w - 8.0 * MM, 3.0 * MM, h - 8.0 * MM), "rubber:#16181c", bevel=0.3 * MM, segs=1)
    # Bottom, side ends, and front pocket wall.
    pb.box((0, d * 0.5, -h * 0.5 + wall), (w, d, wall * 2.0), recipe, bevel=2.0 * MM)
    for sx in (-1, 1):
        pb.box((sx * (w * 0.5 - wall), d * 0.5, 0), (wall * 2.0, d, h), recipe, bevel=2.0 * MM)
    pb.box((0, d - wall * 0.7, -4.0 * MM), (w - 4.0 * MM, wall * 1.6, h - 8.0 * MM), recipe, bevel=2.2 * MM)
    # Rolled grab lip along top edge.
    pb.cyl((-w * 0.5 + 4.0 * MM, d - wall * 0.5, h * 0.5 - 6.0 * MM), (w * 0.5 - 4.0 * MM, d - wall * 0.5, h * 0.5 - 6.0 * MM), 6.0 * MM, 6.0 * MM, segs=12, recipe=recipe, bevel=1.0 * MM)
    return [pb.build(name, collection=col)]


def fire_bottle(
    height_mm: float = 310.0,
    diameter_mm: float = 88.0,
    lod: str = "full",
    name: str = "fire_bottle",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Cabin red fire extinguisher bottle with brass valve, pressure gauge, horn, pin, and twin clamp bracket."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    body_h = height_mm * 0.72 * MM
    pb = PartBuilder(lod)

    # Mounting cradle rail along Y=0.
    pb.box((0, 3.0 * MM, 0), (36.0 * MM, 6.0 * MM, body_h * 0.92), "metal_anodised:#32363c", bevel=1.2 * MM)
    cy = r + 9.0 * MM
    # Red cylinder body + domed shoulder.
    pb.cyl((0, cy, -body_h * 0.5), (0, cy, body_h * 0.42), r, r, segs=24, recipe="paint_gloss:#b82018,0.2", bevel=3.5 * MM)
    pb.sphere((0, cy, body_h * 0.40), r, "paint_gloss:#b82018,0.2", segs_u=24, segs_v=12, scale=(1.0, 1.0, 0.48))
    # Printed label band around belly.
    pb.cyl((0, cy, -body_h * 0.22), (0, cy, body_h * 0.24), r + 0.6 * MM, r + 0.6 * MM, segs=24, recipe="decal:#e4dfd2,0.2", bevel=0.3 * MM, cap0=False, cap1=False)
    # Twin stainless mounting bands.
    for sz in (-0.28, 0.24):
        pb.cyl((0, cy, body_h * sz - 9.0 * MM), (0, cy, body_h * sz + 9.0 * MM), r + 2.2 * MM, r + 2.2 * MM, segs=24, recipe="metal_bare:#9aa0a6", bevel=0.5 * MM, cap0=False, cap1=False)
        pb.box((r + 4.0 * MM, cy, body_h * sz), (9.0 * MM, 12.0 * MM, 18.0 * MM), "metal_chrome", bevel=1.0 * MM, segs=1)

    # Brass valve collar, squeeze levers, safety ring pin, mini gauge, black discharge nozzle.
    top_z = body_h * 0.40 + r * 0.44
    pb.cyl((0, cy, top_z), (0, top_z + 24.0 * MM, top_z), 12.0 * MM, 12.0 * MM, segs=14, recipe="metal_bare:#bfa054", bevel=1.0 * MM) if False else None
    pb.cyl((0, cy, top_z - 4.0 * MM), (0, cy, top_z + 26.0 * MM), 12.5 * MM, 11.5 * MM, segs=16, recipe="metal_bare:#bfa054", bevel=1.0 * MM)
    # Carry handle & trigger lever.
    pb.box((-24.0 * MM, cy, top_z + 18.0 * MM), (48.0 * MM, 10.0 * MM, 5.0 * MM), "metal_anodised:#2a2e34", bevel=1.0 * MM, segs=1)
    pb.box((-26.0 * MM, cy, top_z + 30.0 * MM), (52.0 * MM, 9.0 * MM, 4.5 * MM), "metal_bare:#9aa0a6", bevel=1.0 * MM, segs=1, rot=Matrix.Rotation(math.radians(-14), 4, "Y"))
    # Mini pressure gauge facing +Y.
    pb.cyl((0, cy + 10.0 * MM, top_z + 13.0 * MM), (0, cy + 17.0 * MM, top_z + 13.0 * MM), 8.5 * MM, 8.5 * MM, segs=14, recipe="metal_chrome", bevel=0.8 * MM)
    pb.cyl((0, cy + 16.5 * MM, top_z + 13.0 * MM), (0, cy + 17.6 * MM, top_z + 13.0 * MM), 7.0 * MM, 7.0 * MM, segs=14, recipe="lamp:#34a848", bevel=0.2 * MM)
    # Discharge nozzle horn.
    pb.cyl((10.0 * MM, cy, top_z + 14.0 * MM), (48.0 * MM, cy + 6.0 * MM, top_z + 18.0 * MM), 6.0 * MM, 11.5 * MM, segs=14, recipe="plastic_hard:#202328", bevel=0.8 * MM)
    # Yellow safety pull ring.
    pb.torus((10.0 * MM, cy + 12.0 * MM, top_z + 25.0 * MM), 9.0 * MM, 1.5 * MM, seg_u=14, seg_v=6, recipe="hazard:#e2b21c", axis="Y")
    return [pb.build(name, collection=col)]


def seat_belt(
    drop_mm: float = 760.0,
    webbing_recipe: str = "webbing:#7c705c,0.3",
    lod: str = "full",
    name: str = "seat_belt",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """B-pillar 3-point seat belt: D-ring anchor loop, draped hanging webbing, chrome tongue, and red-button buckle stalk."""
    col = collection or ensure_collection()
    drop = drop_mm * MM
    w_belt = 47.0 * MM
    pb = PartBuilder(lod)

    # Upper B-pillar D-ring swivel anchor at Z = 0.
    pb.cyl((0, 0.0, 0), (0, 14.0 * MM, 0), 14.0 * MM, 12.0 * MM, segs=16, recipe="plastic_hard:#2c3036", bevel=1.5 * MM)
    pb.box((0, 15.0 * MM, -18.0 * MM), (62.0 * MM, 8.0 * MM, 44.0 * MM), "plastic_hard:#2b2f35", bevel=2.2 * MM)
    pb.box((0, 16.0 * MM, -32.0 * MM), (w_belt + 6.0 * MM, 6.0 * MM, 8.0 * MM), "metal_chrome", bevel=1.0 * MM, segs=1)

    # Hanging woven webbing strap with gentle natural drape along -Z.
    rings = []
    n_seg = 10 if not pb.is_light else 5
    for i in range(n_seg + 1):
        t = i / n_seg
        z = -34.0 * MM - t * (drop - 50.0 * MM)
        y = 16.0 * MM + math.sin(t * math.pi) * 26.0 * MM + t * 14.0 * MM
        x_off = math.sin(t * math.pi * 1.1) * 14.0 * MM
        hw = w_belt * 0.5
        ht = 1.6 * MM
        rings.append([
            (x_off - hw, y - ht, z),
            (x_off + hw, y - ht, z),
            (x_off + hw, y + ht, z),
            (x_off - hw, y + ht, z),
        ])
    pb.loft(rings, webbing_recipe, closed_ring=True, cap0=True, cap1=True, smooth=False)

    # Chrome latch tongue resting mid-way down the belt.
    tz = -drop * 0.48
    ty = 16.0 * MM + math.sin(0.48 * math.pi) * 26.0 * MM + 0.48 * 14.0 * MM
    pb.box((8.0 * MM, ty + 3.0 * MM, tz), (56.0 * MM, 7.0 * MM, 34.0 * MM), "plastic_hard:#25292e", bevel=1.8 * MM)
    pb.box((48.0 * MM, ty + 3.0 * MM, tz), (36.0 * MM, 3.0 * MM, 22.0 * MM), "metal_chrome", bevel=0.6 * MM, segs=1)

    # Floor anchor bracket at bottom.
    pb.box((0, 14.0 * MM, -drop + 16.0 * MM), (36.0 * MM, 18.0 * MM, 38.0 * MM), "metal_anodised:#32363c", bevel=1.5 * MM)
    pb.screw_head((0, 23.0 * MM, -drop + 16.0 * MM), 6.5 * MM, 3.0 * MM, "metal_bare")

    # Separate buckle receiver stalk beside hip (offset +160 mm in X on shelf; repositionable in layouts).
    bx = 130.0 * MM
    bz = -drop + 95.0 * MM
    pb.tube([(bx, 18.0 * MM, -drop + 20.0 * MM), (bx, 28.0 * MM, bz - 45.0 * MM)], 9.0 * MM, segs=10, recipe="rubber:#222529")
    pb.box((bx, 30.0 * MM, bz), (46.0 * MM, 22.0 * MM, 62.0 * MM), "plastic_hard:#24282d", bevel=2.5 * MM)
    pb.box((bx, 30.0 * MM, bz + 28.0 * MM), (30.0 * MM, 15.0 * MM, 14.0 * MM), "paint_gloss:#c82820", bevel=1.4 * MM)

    return [pb.build(name, collection=col)]
