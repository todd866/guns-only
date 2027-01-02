"""Parametric hull equations and bmesh builders for the heavy attack helicopter exterior.

Coordinates:
  - Body axes (metres): +X right, +Y up, +Z forward
  - Blender axes (metres): +X left (-x_body), -Y forward (-z_body), +Z up (+y_body)
  - GLB export converts Blender -> glTF (+X left, +Y up, +Z forward); `guns-models` mirrors X back.

Material routing:
  - `skin`              : matte dark olive painted exterior airframe (receives winter apron snow dusting)
  - `plain`             : non-snow metal/dark hardware, blades, gun, exhaust interior, cockpit interior
  - `canopy_glass`      : flat laminated bulletproof glazing (drawn in glass.wgsl, never snow)
  - `visor`             : dark glossy optical windows, sensor lenses, crew helmet visors
  - `tyre`              : matte carbon-black aircraft rubber tyres
  - `light_red/green/white`: navigation & anti-collision lamp lenses in sculpted housings
"""

from __future__ import annotations

import math
from typing import Sequence

import bpy
import bmesh
from mathutils import Matrix, Vector

from ..common import ensure_collection, recipe_material


def b2bl(x: float, y: float, z: float) -> tuple[float, float, float]:
    """Body (+X right, +Y up, +Z fwd) -> Blender (+X left, -Y fwd, +Z up)."""
    return (-x, -z, y)


def v_b2bl(x: float, y: float, z: float) -> Vector:
    return Vector((-x, -z, y))


def clamp(v: float, lo: float, hi: float) -> float:
    return lo if v < lo else (hi if v > hi else v)


def smoothstep(e0: float, e1: float, x: float) -> float:
    if e1 == e0:
        return 0.0 if x < e0 else 1.0
    t = clamp((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


# Shared workshop material recipe tags (mapped cleanly to GLB slots on export):
# Painted airframe (`skin`) vs matte/metallic hardware (`plain`) vs special slots.
OLIVE_SKIN = "skin"
OLIVE_DARK = "skin_dark"        # maps to `skin` in guns-models (slightly darker olive panel / recess)
ANTIGLARE = "skin_antiglare"    # maps to `skin` (mist-grey anti-glare strip ahead of front glass)
FRAME_OLIVE = "canopy_frame"    # maps to `skin` in guns-models (thin chamfered canopy mullions)
RADOME_SKIN = "radome"          # maps to `skin` in guns-models (radar dome upper housing)

SEAL_BLK = "rubber:#0e1012,0.22"
RUBBER_DARK = "rubber:#151719,0.28"
GUNMETAL = "metal_anodised:#2b2f33,0.30"
STEEL_DARK = "metal_cast:#3a3f44,0.36"
BARE_METAL = "metal_bare:#b4bcc2,0.22"
CHROME_ROD = "metal_chrome:#dce2e8,0.06"
EXHAUST_METAL = "metal_cast:#252321,0.52"
EXHAUST_CAVITY = "rubber:#070708,0.10"
BLADE_DARK = "paint_satin:#272a27,0.36"
BLADE_EDGE = "metal_bare:#a9afb0,0.26"
CREW_SUIT = "cloth_suit:#414a39,0.32"
CREW_HELMET = "paint_satin:#3c4435,0.26"
SEAT_DARK = "cloth_seat:#282b29,0.40"
WEBBING = "webbing:#787259,0.35"
COAMING = "vinyl_coaming:#1b1d20,0.32"
HAZARD_MAT = "hazard:#d4a018,0.28"

CANOPY_GLASS = "canopy_glass"
VISOR_GLASS = "visor"
TYRE_MAT = "tyre"
LIGHT_RED = "light_red"
LIGHT_GREEN = "light_green"
LIGHT_WHITE = "light_white"


# =============================================================================
# AIRCRAFT CROSS-SECTION & AIRFOIL HELPERS
# =============================================================================

def naca_cambered(u: float, thick: float = 0.12, camber: float = 0.02, p_cam: float = 0.40) -> tuple[float, float]:
    """Return `(y_upper, y_lower)` thickness offsets (in chord units) at chord fraction `u` in [0, 1]."""
    u = clamp(u, 0.0, 1.0)
    yt = 5.0 * thick * (
        0.2969 * math.sqrt(max(u, 1e-6))
        - 0.1260 * u
        - 0.3516 * u * u
        + 0.2843 * u * u * u
        - 0.1015 * u * u * u * u
    )
    if camber <= 0.0:
        return (yt, -yt)
    if u < p_cam:
        yc = camber / (p_cam * p_cam) * (2.0 * p_cam * u - u * u)
    else:
        yc = camber / ((1.0 - p_cam) ** 2) * ((1.0 - 2.0 * p_cam) + 2.0 * p_cam * u - u * u)
    return (yc + yt, yc - yt)


def airfoil_ring_2d(n_side: int = 8, thick: float = 0.12, camber: float = 0.02) -> list[tuple[float, float]]:
    """Closed 2D airfoil profile `(u_chord, y_thick)` with u in [0 (LE) .. 1 (TE)], counter-clockwise."""
    # Cosine spacing for crisp leading edge & clean trailing edge
    us = [0.5 * (1.0 - math.cos(math.pi * i / n_side)) for i in range(n_side + 1)]
    pts: list[tuple[float, float]] = []
    # Upper surface LE -> TE
    for u in us:
        yu, _ = naca_cambered(u, thick=thick, camber=camber)
        pts.append((u, yu))
    # Blunt 3 mm trailing edge tab so normals never collapse
    te_half = max(0.004, thick * 0.03)
    pts[-1] = (1.0, te_half)
    pts.append((1.0, -te_half))
    # Lower surface TE -> LE (skip endpoints)
    for u in reversed(us[1:-1]):
        _, yl = naca_cambered(u, thick=thick, camber=camber)
        pts.append((u, yl))
    return pts


def slab_fuselage_section(
    z: float,
    hw_bot: float,
    hw_mid: float,
    hw_top: float,
    y_keel: float,
    y_chine: float,
    y_shoulder: float,
    y_top: float,
    keel_flat: float = 0.24,
) -> list[tuple[float, float, float]]:
    """Crisp angular flat-slab helicopter fuselage cross-section (14 points, closed loop).

    Produces a distinct flat belly keel, crisp lower chine bevel, flat slab vertical/tumbled flanks,
    bevelled upper shoulder, and flat-crowned upper deck — zero sausage/egg roundness!
    Order: bottom-center -> right side up -> top-center -> left side down.
    """
    kf = min(keel_flat, hw_bot * 0.85)
    # Subtle 12 mm edge chamfers along major corners so light catches crisp structural bevels
    pts_r = [
        (0.0, y_keel),
        (kf, y_keel + 0.006),
        (hw_bot, y_chine),
        (hw_mid, lerp(y_chine, y_shoulder, 0.22)),
        (hw_mid, lerp(y_chine, y_shoulder, 0.78)),
        (hw_top, y_shoulder),
        (hw_top * 0.58, lerp(y_shoulder, y_top, 0.84)),
        (0.0, y_top),
    ]
    pts: list[tuple[float, float, float]] = [(x, y, z) for x, y in pts_r]
    for x, y in reversed(pts_r[1:-1]):
        pts.append((-x, y, z))
    return pts


# =============================================================================
# GUNSHIP BMESH BUILDER
# =============================================================================

class GunshipMesh:
    """Builds clean, manifold, multi-material aircraft geometry in body metres."""

    def __init__(self, name: str, lod: str = "full", collection: bpy.types.Collection | None = None):
        self.name = name
        self.lod = lod
        self.col = collection or ensure_collection("Gunship")
        self.bm = bmesh.new()
        self.mats: list[str] = []
        self._mat_idx: dict[str, int] = {}

    def mat(self, recipe: str) -> int:
        idx = self._mat_idx.get(recipe)
        if idx is None:
            idx = len(self.mats)
            self.mats.append(recipe)
            self._mat_idx[recipe] = idx
        return idx

    def _v(self, p_body: Sequence[float]) -> bmesh.types.BMVert:
        return self.bm.verts.new(b2bl(p_body[0], p_body[1], p_body[2]))

    def quad(
        self,
        pts: Sequence[tuple[float, float, float]],
        recipe: str,
        smooth: bool = False,
        out_dir: tuple[float, float, float] | None = None,
    ) -> bmesh.types.BMFace | None:
        mi = self.mat(recipe)
        vs = [self._v(p) for p in pts]
        try:
            f = self.bm.faces.new(vs)
        except ValueError:
            return None
        f.material_index = mi
        f.smooth = smooth
        if out_dir is not None:
            f.normal_update()
            od = Vector(b2bl(*out_dir))
            if f.normal.dot(od) < 0.0:
                f.normal_flip()
        return f

    def grid(
        self,
        pts: list[list[tuple[float, float, float]]],
        recipe: str,
        smooth: bool = True,
        out_dir: tuple[float, float, float] | None = None,
        closed_u: bool = False,
        closed_v: bool = False,
    ) -> list[bmesh.types.BMFace]:
        mi = self.mat(recipe)
        nu, nv = len(pts), len(pts[0])
        vg = [[self._v(p) for p in row] for row in pts]
        u_end = nu if closed_u else nu - 1
        v_end = nv if closed_v else nv - 1
        dir_bl = Vector(b2bl(*out_dir)) if out_dir is not None else None
        faces: list[bmesh.types.BMFace] = []
        for iu in range(u_end):
            iu1 = (iu + 1) % nu
            for iv in range(v_end):
                iv1 = (iv + 1) % nv
                q = [vg[iu][iv], vg[iu1][iv], vg[iu1][iv1], vg[iu][iv1]]
                if len({v for v in q}) < 3:
                    continue
                try:
                    f = self.bm.faces.new(q)
                except ValueError:
                    continue
                f.material_index = mi
                f.smooth = smooth
                if dir_bl is not None:
                    f.normal_update()
                    if f.normal.dot(dir_bl) < 0.0:
                        f.normal_flip()
                faces.append(f)
        return faces

    def loft_rings(
        self,
        rings: list[list[tuple[float, float, float]]],
        recipe: str,
        closed_ring: bool = True,
        cap0: bool = False,
        cap1: bool = False,
        smooth: bool = True,
        recalc: bool = True,
    ) -> list[bmesh.types.BMFace]:
        mi = self.mat(recipe)
        vr = [[self._v(p) for p in ring] for ring in rings]
        faces: list[bmesh.types.BMFace] = []
        n = len(vr[0])
        k_end = n if closed_ring else n - 1
        for i in range(len(vr) - 1):
            r0, r1 = vr[i], vr[i + 1]
            for k in range(k_end):
                k1 = (k + 1) % n
                try:
                    f = self.bm.faces.new([r0[k], r0[k1], r1[k1], r1[k]])
                    f.material_index = mi
                    f.smooth = smooth
                    faces.append(f)
                except ValueError:
                    pass
        if cap0 and len(vr[0]) >= 3:
            try:
                f = self.bm.faces.new(list(reversed(vr[0])))
                f.material_index = mi
                f.smooth = False
                faces.append(f)
            except ValueError:
                pass
        if cap1 and len(vr[-1]) >= 3:
            try:
                f = self.bm.faces.new(vr[-1])
                f.material_index = mi
                f.smooth = False
                faces.append(f)
            except ValueError:
                pass
        if recalc and closed_ring and cap0 and cap1 and faces:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        return faces

    def tube(
        self,
        path: Sequence[tuple[float, float, float]],
        radii: float | Sequence[float],
        recipe: str,
        sides: int = 12,
        cap0: bool = True,
        cap1: bool = True,
        smooth: bool = True,
        oval: tuple[float, float] = (1.0, 1.0),
    ) -> list[bmesh.types.BMFace]:
        n_pts = len(path)
        rad_list = [radii] * n_pts if isinstance(radii, (int, float)) else list(radii)
        rings: list[list[tuple[float, float, float]]] = []
        prev_u: Vector | None = None
        for i, p in enumerate(path):
            pv = Vector(p)
            if i == 0:
                t = (Vector(path[1]) - pv).normalized()
            elif i == n_pts - 1:
                t = (pv - Vector(path[-2])).normalized()
            else:
                t = (Vector(path[i + 1]) - Vector(path[i - 1])).normalized()
            if prev_u is None:
                ref = Vector((0.0, 1.0, 0.0)) if abs(t.y) < 0.85 else Vector((1.0, 0.0, 0.0))
                u = t.cross(ref).normalized()
            else:
                u = prev_u - t * prev_u.dot(t)
                u = u.normalized() if u.length > 1e-6 else t.cross(Vector((0.0, 1.0, 0.0))).normalized()
            v = t.cross(u).normalized()
            prev_u = u
            r = rad_list[i]
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                q = pv + (u * (math.cos(a) * oval[0]) + v * (math.sin(a) * oval[1])) * r
                ring.append((q.x, q.y, q.z))
            rings.append(ring)
        return self.loft_rings(rings, recipe, closed_ring=True, cap0=cap0, cap1=cap1, smooth=smooth)

    def box(
        self,
        center: tuple[float, float, float],
        size: tuple[float, float, float],
        recipe: str,
        bevel: float = 0.005,
        segs: int = 1,
        rot_body: tuple[float, float, float] | None = None,
        smooth: bool = True,
    ) -> list[bmesh.types.BMFace]:
        """Bevelled block in body coordinates (`size` = full X, Y, Z extents)."""
        mi = self.mat(recipe)
        sx, sy, sz = size
        mat = Matrix.Diagonal((sx, sz, sy, 1.0))
        ret = bmesh.ops.create_cube(self.bm, size=1.0, matrix=mat)
        verts = ret["verts"]
        edges = list({e for v in verts for e in v.link_edges})
        faces = list({f for v in verts for f in v.link_faces})
        for f in faces:
            f.material_index = mi
            f.smooth = smooth
        if bevel > 0.0 and segs > 0 and min(sx, sy, sz) >= 0.035:
            lim = min(sx, sy, sz) * 0.42
            b = min(bevel, lim)
            res = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=b,
                offset_type="OFFSET",
                segments=1,
                profile=0.55,
                affect="EDGES",
                clamp_overlap=True,
            )
            verts = [v for v in (set(verts) | set(res.get("verts", []))) if v.is_valid]
            faces = list({f for v in verts for f in v.link_faces if f.is_valid} | {f for f in res.get("faces", []) if f.is_valid})
        if rot_body is not None:
            rx, ry, rz = rot_body
            # Body Euler (pitch X, yaw Y, roll Z) -> Blender axes
            rot_m = Matrix.Rotation(-rx, 4, "X") @ Matrix.Rotation(-rz, 4, "Y") @ Matrix.Rotation(ry, 4, "Z")
            bmesh.ops.transform(self.bm, matrix=rot_m, verts=verts)
        bmesh.ops.translate(self.bm, vec=v_b2bl(*center), verts=verts)
        for f in faces:
            if f.is_valid:
                f.material_index = mi
                f.smooth = smooth
        return [f for f in faces if f.is_valid]

    def revolved(
        self,
        profile_rz: Sequence[tuple[float, float]],
        center_body: tuple[float, float, float],
        axis_body: tuple[float, float, float],
        recipe: str,
        sides: int = 20,
        smooth: bool = True,
        closed_profile: bool = False,
        cap0: bool = False,
        cap1: bool = False,
        outward: bool = True,
    ) -> list[bmesh.types.BMFace]:
        ax = Vector(axis_body).normalized()
        ref = Vector((0.0, 1.0, 0.0)) if abs(ax.y) < 0.85 else Vector((1.0, 0.0, 0.0))
        u = ax.cross(ref).normalized()
        v = ax.cross(u).normalized()
        c = Vector(center_body)
        rings: list[list[tuple[float, float, float]]] = []
        for r, z_off in profile_rz:
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                q = c + ax * z_off + (u * math.cos(a) + v * math.sin(a)) * r
                ring.append((q.x, q.y, q.z))
            rings.append(ring)
        if closed_profile:
            rings.append(rings[0])
        faces = self.loft_rings(rings, recipe, closed_ring=True, cap0=cap0, cap1=cap1, smooth=smooth, recalc=False)
        if closed_profile and faces:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        elif faces:
            # Explicitly orient every quad face radially outward (or inward for inner cavities) in Blender axes!
            c_bl = Vector(b2bl(*center_body))
            ax_bl = Vector(b2bl(*axis_body)).normalized()
            sign = 1.0 if outward else -1.0
            n_caps = int(cap0) + int(cap1)
            side_faces = faces[:-n_caps] if n_caps else faces
            for f in side_faces:
                f.normal_update()
                fc = f.calc_center_median()
                d_ax = fc - c_bl
                rad = d_ax - ax_bl * d_ax.dot(ax_bl)
                if rad.length > 1e-6 and f.normal.dot(rad) * sign < 0.0:
                    f.normal_flip()
            cap_idx = len(side_faces)
            if cap0 and cap_idx < len(faces):
                f0 = faces[cap_idx]
                f0.normal_update()
                if f0.normal.dot(-ax_bl) * sign < 0.0:
                    f0.normal_flip()
                cap_idx += 1
            if cap1 and cap_idx < len(faces):
                f1 = faces[cap_idx]
                f1.normal_update()
                if f1.normal.dot(ax_bl) * sign < 0.0:
                    f1.normal_flip()
        return faces

    def strut(
        self,
        p0: tuple[float, float, float],
        p1: tuple[float, float, float],
        w0: float,
        h0: float,
        w1: float | None = None,
        h1: float | None = None,
        recipe: str = FRAME_OLIVE,
        bevel: float = 0.003,
    ) -> None:
        """Rectangular bevelled bar between two 3D body points (ideal for canopy frames & struts)."""
        a = Vector(p0)
        b = Vector(p1)
        d = b - a
        L = d.length
        if L < 1e-5:
            return
        t = d / L
        ref = Vector((0.0, 1.0, 0.0)) if abs(t.y) < 0.88 else Vector((1.0, 0.0, 0.0))
        u = t.cross(ref).normalized()
        v = t.cross(u).normalized()
        if w1 is None:
            w1 = w0
        if h1 is None:
            h1 = h0

        def ring(pt: Vector, hw: float, hh: float) -> list[tuple[float, float, float]]:
            # Crisp 4-point bar for thin mullions/seals/slats; octagonal bevelled section for larger structural struts!
            c = min(bevel, hw * 0.4, hh * 0.4)
            if c <= 1e-4 or min(hw, hh) < 0.022:
                pts2 = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            else:
                pts2 = [
                    (-hw + c, -hh), (hw - c, -hh), (hw, -hh + c), (hw, hh - c),
                    (hw - c, hh), (-hw + c, hh), (-hw, hh - c), (-hw, -hh + c),
                ]
            out = []
            for su, sv in pts2:
                q = pt + u * su + v * sv
                out.append((q.x, q.y, q.z))
            return out

        self.loft_rings([ring(a, w0 * 0.5, h0 * 0.5), ring(b, w1 * 0.5, h1 * 0.5)],
                        recipe, closed_ring=True, cap0=True, cap1=True, smooth=False)

    def raised_hatch(
        self,
        center: tuple[float, float, float],
        normal: tuple[float, float, float],
        u_dir: tuple[float, float, float],
        width: float,
        height: float,
        depth: float = 0.008,
        gap: float = 0.003,
        recipe: str = OLIVE_SKIN,
        gap_recipe: str = SEAL_BLK,
        hinges: int = 2,
    ) -> None:
        """Model a raised access door/hatch with a recessed 2-3 mm dark perimeter gap & hinge lugs.
        Every face is explicitly oriented outward along `normal` so hatches never flip black."""
        c = Vector(center)
        n = Vector(normal).normalized()
        u = Vector(u_dir)
        u = (u - n * u.dot(n)).normalized()
        v = n.cross(u).normalized()
        hw, hh = width * 0.5, height * 0.5

        def rect_ring(rw: float, rh: float, off: float) -> list[tuple[float, float, float]]:
            return [
                tuple(c - u * rw - v * rh + n * off),
                tuple(c + u * rw - v * rh + n * off),
                tuple(c + u * rw + v * rh + n * off),
                tuple(c - u * rw + v * rh + n * off),
            ]

        # 1. Dark 2-3 mm recessed perimeter seam backing plate
        r_out = rect_ring(hw + gap, hh + gap, 0.0015)
        self.quad(r_out, gap_recipe, smooth=False, out_dir=tuple(n))

        # 2. Bevelled olive hatch plate proud of the gap (closed manifold solid with outward normals!)
        r_base = rect_ring(hw, hh, 0.002)
        r_top = rect_ring(hw - 0.003, hh - 0.003, depth)
        self.quad(r_top, recipe, smooth=False, out_dir=tuple(n))
        edge_dirs = [tuple(-v), tuple(u), tuple(v), tuple(-u)]
        for i in range(4):
            j = (i + 1) % 4
            self.quad([r_base[i], r_base[j], r_top[j], r_top[i]], recipe, smooth=False, out_dir=edge_dirs[i])

        # 3. Small hinge barrels along top edge (+v)
        for i in range(min(hinges, 2)):
            frac = -0.30 + 0.60 * i if hinges > 1 else 0.0
            hp = c + u * (frac * width) + v * (hh + 0.004) + n * (depth * 0.7)
            p0 = hp - u * 0.018
            p1 = hp + u * 0.018
            self.strut(tuple(p0), tuple(p1), 0.012, 0.012, recipe=STEEL_DARK, bevel=0.0)

    def louver_bank(
        self,
        center: tuple[float, float, float],
        normal: tuple[float, float, float],
        u_dir: tuple[float, float, float],
        width: float,
        height: float,
        count: int = 6,
        recipe: str = OLIVE_DARK,
        cavity_recipe: str = EXHAUST_CAVITY,
    ) -> None:
        """Recessed cooling louver bank with dark backing cavity and angled slat vanes."""
        c = Vector(center)
        n = Vector(normal).normalized()
        u = Vector(u_dir)
        u = (u - n * u.dot(n)).normalized()
        v = n.cross(u).normalized()
        hw, hh = width * 0.5, height * 0.5

        # Dark cavity backing plate
        r_back = [
            tuple(c - u * hw - v * hh + n * 0.0015),
            tuple(c + u * hw - v * hh + n * 0.0015),
            tuple(c + u * hw + v * hh + n * 0.0015),
            tuple(c - u * hw + v * hh + n * 0.0015),
        ]
        self.quad(r_back, cavity_recipe, smooth=False, out_dir=tuple(n))
        # Outer thin frame rim
        for s_v in (-1.0, 1.0):
            p0 = c - u * hw + v * (s_v * hh) + n * 0.006
            p1 = c + u * hw + v * (s_v * hh) + n * 0.006
            self.strut(tuple(p0), tuple(p1), 0.008, 0.010, recipe=recipe, bevel=0.0)
        for s_u in (-1.0, 1.0):
            p0 = c + u * (s_u * hw) - v * hh + n * 0.006
            p1 = c + u * (s_u * hw) + v * hh + n * 0.006
            self.strut(tuple(p0), tuple(p1), 0.008, 0.010, recipe=recipe, bevel=0.0)
        # Angled louver slats
        step = width / max(1, count + 1)
        for i in range(1, count + 1):
            su = -hw + i * step
            p0 = c + u * su - v * (hh * 0.88) + n * 0.009
            p1 = c + u * su + v * (hh * 0.88) + n * 0.009
            self.strut(tuple(p0), tuple(p1), 0.007, 0.011, recipe=recipe, bevel=0.0)

    def finish(
        self,
        glb_node: str,
        origin_body: tuple[float, float, float] | None = None,
        parent: bpy.types.Object | None = None,
        weighted_normals: bool = True,
        extras: dict | None = None,
    ) -> bpy.types.Object:
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=1e-5)
        if origin_body is not None:
            pivot_bl = v_b2bl(*origin_body)
            bmesh.ops.translate(self.bm, vec=-pivot_bl, verts=self.bm.verts)
        mesh = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for rec in self.mats:
            mesh.materials.append(recipe_material(rec))
        obj = bpy.data.objects.new(self.name, mesh)
        self.col.objects.link(obj)
        if origin_body is not None:
            obj.location = v_b2bl(*origin_body)
        if parent is not None:
            # Store location relative to parent in Blender axes
            obj.parent = parent
            obj.location = obj.location - parent.location
        obj["ws_glb_node"] = glb_node
        if extras:
            for k, val in extras.items():
                obj[f"ws_ex_{k}"] = val
        if weighted_normals and len(mesh.polygons) > 0:
            mod = obj.modifiers.new("WeightedNormal", "WEIGHTED_NORMAL")
            mod.keep_sharp = False
            mod.weight = 50
        return obj
