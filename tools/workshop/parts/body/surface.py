"""Parametric curved-surface equations and bmesh builders for exterior vehicle bodies.

Every exterior panel evaluates the same continuous hull equations so highlights,
shoulder creases, tumblehome, and shut lines stay aligned to sub-millimetre accuracy.
"""

from __future__ import annotations

import math
from typing import Callable, Sequence

import bpy
import bmesh
from mathutils import Matrix, Vector

from ..common import ensure_collection, recipe_material


# =============================================================================
# COORDINATE CONVERSION (car-floor metres <-> Blender metres)
# =============================================================================

def c2b(x: float, y: float, z: float) -> tuple[float, float, float]:
    """Car-floor (+X right, +Y up, +Z fwd) -> Blender (+X left, -Y fwd, +Z up)."""
    return (-x, -z, y)


def v_c2b(x: float, y: float, z: float) -> Vector:
    return Vector((-x, -z, y))


def clamp(v: float, lo: float, hi: float) -> float:
    return lo if v < lo else (hi if v > hi else v)


def smoothstep(e0: float, e1: float, x: float) -> float:
    if e1 == e0:
        return 0.0 if x < e0 else 1.0
    t = clamp((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


# =============================================================================
# CONTINUOUS KODIAK EXTERIOR HULL EQUATIONS (car-floor metres)
# =============================================================================
# Dimensions:
#   Length: -3.165 m (rear bumper) .. +2.74 m (front bumper) = 5.905 m
#   Width:  -1.00 m .. +1.00 m (2.00 m across flanks; +/-1.038 m at arch lips)
#   Height: 0.00 m (road) .. 1.920 m (roof crown), 1.950 m (roof marker lamps)
#   Axles:  front Z = +1.62 m, rear Z = -1.98 m, track = 1.70 m, tyre R = 0.415 m (0.83 m dia)
#   Sills:  0.468 m rocker bottom (~0.45 m daylight under sills)

AXLE_F = 1.62
AXLE_R = -1.98
ROCKER_Y = 0.468
ARCH_CY = 0.430
ARCH_R_INNER = 0.502   # ~11 cm (hand's width) above 0.415 m tyre at rest + bump/steer clearance
ARCH_R_LIP = 0.540     # outer flare rolled lip radius
ARCH_R_BLEND = 0.640   # where flare blends smoothly into body flank


def nose_plan_z(x: float) -> float:
    """Bluff upright full-size truck front nose plan-view sweep (Z at given X)."""
    ax = abs(x)
    return 2.668 - 0.036 * (ax * ax) - 0.145 * max(0.0, ax - 0.74) ** 1.45


def tail_plan_z(x: float) -> float:
    """Subtle plan-view crown of the rear tailgate/bed end."""
    ax = abs(x)
    return -3.072 + 0.018 * (ax * ax)


def flank_x(y: float, z: float, with_flare: bool = True) -> float:
    """Right-side (+X) curved body surface from rocker (y=0.468) to beltline (y=1.15..1.185).

    Includes:
    - Barrel curvature across vertical height
    - Crisp horizontal shoulder line at y=1.055 running unbroken from headlamp to taillamp
    - Subtle lower character crease / scallop at y=0.64..0.72
    - Gentle plan-view taper at nose (z > 2.15) and subtle tail corner wrap (z < -2.85)
    - Smooth sculpted wheel arch flares around front (+1.62) and rear (-1.98) axles
    """
    # Base half-width: 0.992 m at widest barrel midpoint
    half_w = 0.992

    # Gentle plan-view nose & tail tuck (broader, squarer working-truck corners!)
    if z > 2.12:
        t = smoothstep(2.12, 2.66, z)
        half_w -= 0.068 * (t * t)
    elif z < -2.82:
        t = smoothstep(-2.82, -3.08, z)
        half_w -= 0.024 * (t * t)

    # Vertical barrel curvature: widest around y=0.84, tucked cleanly toward higher 0.468 m rocker & upper beltline
    rocker_tuck = -0.064 * (1.0 - smoothstep(0.458, 0.650, y)) ** 1.6

    # Mid-body gentle convex barrel (peaking around y = 0.85)
    mid_u = (y - 0.85) / 0.34
    barrel = 0.014 * (1.0 - clamp(mid_u * mid_u, 0.0, 1.0))

    # Crisp continuous shoulder line at y = 1.055 (projects outward ~14 mm, then rolls cleanly into beltline)
    sh_d = (y - 1.055) / 0.055
    shoulder = 0.015 * math.exp(-sh_d * sh_d * 2.2)
    # Above shoulder (y: 1.055 -> 1.185): smooth inward shoulder roll toward window sill / hood / bed cap
    belt_roll = -0.078 * smoothstep(1.055, 1.185, y) ** 1.35

    # Subtle lower body scallop recess (between y = 0.61 and 0.73) for crisp light break
    sc_d = (y - 0.66) / 0.055
    scallop = -0.010 * math.exp(-sc_d * sc_d * 1.8) * smoothstep(-2.90, -2.55, z) * (1.0 - smoothstep(2.15, 2.55, z))

    x = half_w + rocker_tuck + barrel + shoulder + belt_roll + scallop

    # Sculpted wheel arch flares around front and rear axles
    if with_flare:
        for az in (AXLE_F, AXLE_R):
            r = math.hypot(z - az, y - ARCH_CY)
            if ARCH_R_INNER - 0.05 <= r <= ARCH_R_BLEND and y >= ARCH_CY - 0.04:
                # Smooth outward swell peaking right at ARCH_R_LIP (+42 mm proud of flank)
                if r <= ARCH_R_LIP:
                    t = smoothstep(ARCH_R_INNER - 0.02, ARCH_R_LIP, r)
                    flare = 0.042 * t
                else:
                    t = 1.0 - smoothstep(ARCH_R_LIP, ARCH_R_BLEND, r)
                    flare = 0.042 * (t * t * (1.4 - 0.4 * t))
                x += flare

    return x


def arch_cut_y(z: float, r: float = ARCH_R_INNER) -> float:
    """Height of wheel arch circle at longitudinal station z, or -1 if outside wheel opening."""
    for az in (AXLE_F, AXLE_R):
        dz = abs(z - az)
        if dz < r:
            return ARCH_CY + math.sqrt(max(0.0, r * r - dz * dz))
    return -1.0


def beltline_y(z: float) -> float:
    """Beltline / fender / bed-rail height along Z:
    - Cab doors (z in [-0.74, +0.96]): 1.150 m (keeps exact pickup_cab windscreen & door glass alignment)
    - Bed top rail (z <= -0.785): 1.170 m (strong level working-truck bed wall)
    - Front fender top (z > 0.96): kicks up smoothly to 1.185 m and runs nearly dead-level to 1.150 m at nose
      (35 mm drop across 1.60 m so the bonnet stands tall and bluff like a 2005-2015 full-size pickup!).
    """
    if z <= -0.785:
        return 1.170
    if z < -0.735:
        return 1.170 - 0.020 * smoothstep(-0.785, -0.735, z)
    if z <= 0.965:
        return 1.150
    if z < 1.140:
        return 1.150 + 0.035 * smoothstep(0.965, 1.140, z)
    t = smoothstep(1.140, 2.650, z)
    return 1.185 - 0.035 * (t ** 1.15)


def hood_y(x: float, z: float) -> float:
    """Level full-size truck bonnet (Z in [1.008, 2.65]): runs nearly flat from cowl (1.234 m centre)
    to an upright front lip (1.182 m centre — 52 mm total drop, <= 60 mm spec) with a slight crown
    and subtle raised center power dome. Seen from driver eye (-0.40, 1.46, -0.22): last third level.
    """
    ax = abs(x)
    w_edge = flank_x(beltline_y(z), z, with_flare=False)
    u = clamp(ax / max(w_edge, 0.2), 0.0, 1.0)
    # Keep hood outer deck level at 1.185 m back -> 1.150 m front (even right behind A-pillar cowl)
    t_z = smoothstep(1.008, 2.640, z)
    base = 1.185 - 0.035 * (t_z ** 1.15)
    # Gentle transverse crown (~35 mm)
    crown = 0.036 * (1.0 - u * u) * (1.0 - 0.12 * smoothstep(2.35, 2.65, z))
    # Subtle sculpted center power dome (+16 mm at rear fading cleanly toward nose)
    dome_z = smoothstep(1.02, 1.24, z) * (1.0 - smoothstep(2.44, 2.64, z))
    dome_u = 1.0 - smoothstep(0.42, 0.62, u)
    dome = 0.016 * dome_u * dome_z
    # Tight crisp front nose lip roll over the last 75 mm into the upright grille header
    nose_drop = -0.014 * smoothstep(2.55, 2.65, z) ** 1.8
    return base + crown + dome + nose_drop


def roof_half_width(z: float) -> float:
    """Half-width of cab roof at rain drip channel (tumblehome from 0.90 at belt to 0.72 at roof)."""
    # Slightly narrower at A-pillar top than at rear cab header
    t = smoothstep(-0.66, 0.39, z)
    return 0.722 - 0.020 * t


def roof_y(x: float, z: float) -> float:
    """Crowned cab roof surface (Z in [-0.67, +0.40]): slight transverse & fore-aft dome + drip rails."""
    rw = roof_half_width(z)
    u = clamp(abs(x) / max(rw, 0.1), 0.0, 1.0)
    # Fore-aft subtle arch peaking around z = -0.18
    zf = (z + 0.18) / 0.56
    fore_crown = 0.026 * (1.0 - clamp(zf * zf, 0.0, 1.0))
    # Transverse crown + rolled shoulder edge + tiny rain gutter trough at u = 0.90..0.95
    trans_crown = 0.048 * (1.0 - u * u)
    edge_roll = -0.022 * smoothstep(0.84, 1.0, u) ** 2.0
    # Subtle twin roof stiffening ribs (low 3 mm flutes)
    rib = 0.003 * (math.exp(-((abs(x) - 0.24) / 0.045) ** 2) + math.exp(-((abs(x) - 0.48) / 0.045) ** 2)) * (1.0 - smoothstep(0.32, 0.40, z)) * smoothstep(-0.66, -0.56, z)
    return 1.842 + fore_crown + trans_crown + edge_roll + rib


def cab_tumblehome_x(y: float, z: float) -> float:
    """Outer glass/pillar half-width along cab upper greenhouse (y in [1.15, 1.845])."""
    t = clamp((y - 1.150) / (1.842 - 1.150), 0.0, 1.0)
    w_bot = flank_x(1.150, z, with_flare=False)
    w_top = roof_half_width(z)
    # Smooth convex tumblehome curve (bows slightly outward in the middle)
    return w_bot * (1.0 - t) + w_top * t + 0.036 * t * (1.0 - t)


def screen_pt(u: float, t: float) -> tuple[float, float, float]:
    """Curved windscreen surface (u in [-1, 1], t in [0, 1] bottom->top). Matches pickup_cab & driven.rs."""
    bow = 1.0 - u * u
    y = 1.152 + 0.678 * t
    z = 1.005 - 0.615 * t + bow * (0.088 - 0.046 * t)
    w = cab_tumblehome_x(y, z) - 0.014
    return (u * w, y, z)


def side_win_pt(h: float, front: bool, u: float, t: float) -> tuple[float, float, float]:
    """Curved side window surface (h = +/-1, u in [0, 1] rear->front, t in [0, 1] bottom->top)."""
    if front:
        z_bot = -0.025 + 1.005 * u
        z_top = -0.025 + 0.405 * u
    else:
        # Leave a substantial muscular painted C-pillar (~14-18 cm) behind the rear side window!
        z_bot = -0.625 + 0.585 * u
        z_top = -0.540 + 0.500 * u
    y = 1.158 + 0.642 * t
    z = z_bot * (1.0 - t) + z_top * t
    x = h * (cab_tumblehome_x(y, z) - 0.012)
    return (x, y, z)


def rear_win_pt(u: float, t: float) -> tuple[float, float, float]:
    """Curved sliding rear window surface (u in [-1, 1], t in [0, 1] bottom->top)."""
    bow = 1.0 - u * u
    y = 1.182 + 0.608 * t
    z = -0.732 + 0.082 * t - 0.024 * bow
    # Generous painted C-pillar surround flanking the rear glass (matches full-size pickup proportions!)
    w = cab_tumblehome_x(y, z) - 0.095
    return (u * w, y, z)


# =============================================================================
# CURVED-SURFACE BMESH BUILDER
# =============================================================================

class BodyMesh:
    """Builds smooth, manifold, multi-material curved vehicle geometry in car-floor metres."""

    def __init__(self, name: str, lod: str = "full", collection: bpy.types.Collection | None = None):
        self.name = name
        self.lod = lod
        self.col = collection or ensure_collection("Body")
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

    def _v(self, p_car: Sequence[float]) -> bmesh.types.BMVert:
        return self.bm.verts.new(c2b(p_car[0], p_car[1], p_car[2]))

    def _face(self, verts: Sequence[bmesh.types.BMVert], mi: int, smooth: bool = True, out_dir_car: Sequence[float] | None = None):
        if len(verts) < 3:
            return None
        try:
            f = self.bm.faces.new(verts)
        except ValueError:
            return None
        f.material_index = mi
        f.smooth = smooth
        if out_dir_car is not None:
            f.normal_update()
            od = Vector(c2b(out_dir_car[0], out_dir_car[1], out_dir_car[2]))
            if f.normal.dot(od) < 0.0:
                f.normal_flip()
        return f

    def grid(
        self,
        pts: list[list[tuple[float, float, float]]],
        recipe: str,
        smooth: bool = True,
        out_hint_car: tuple[float, float, float] | None = None,
        out_dir_car: tuple[float, float, float] | None = None,
        closed_u: bool = False,
        closed_v: bool = False,
    ) -> list[list[bmesh.types.BMVert]]:
        """Create a smooth quad surface patch from a 2D grid of car-floor points `pts[iu][iv]`."""
        mi = self.mat(recipe)
        nu = len(pts)
        nv = len(pts[0])
        vg = [[self._v(p) for p in row] for row in pts]
        u_end = nu if closed_u else nu - 1
        v_end = nv if closed_v else nv - 1
        hint_bl = Vector(c2b(*out_hint_car)) if out_hint_car is not None else None
        dir_bl = Vector(c2b(*out_dir_car)) if out_dir_car is not None else None
        for iu in range(u_end):
            iu1 = (iu + 1) % nu
            for iv in range(v_end):
                iv1 = (iv + 1) % nv
                quad = [vg[iu][iv], vg[iu1][iv], vg[iu1][iv1], vg[iu][iv1]]
                # Guard against degenerate zero-area quads
                if len({v for v in quad}) < 3:
                    continue
                try:
                    f = self.bm.faces.new(quad)
                except ValueError:
                    continue
                f.material_index = mi
                f.smooth = smooth
                if hint_bl is not None or dir_bl is not None:
                    f.normal_update()
                    target = dir_bl if dir_bl is not None else (hint_bl - f.calc_center_median())
                    if f.normal.dot(target) < 0.0:
                        f.normal_flip()
        return vg

    def loft_rings(
        self,
        rings: list[list[tuple[float, float, float]]],
        recipe: str,
        closed_ring: bool = True,
        cap0: bool = False,
        cap1: bool = False,
        smooth: bool = True,
    ) -> list[bmesh.types.BMFace]:
        """Loft a closed/open tube or sculpted solid through a sequence of cross-section rings."""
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
        if closed_ring and cap0 and cap1 and faces:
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
    ) -> list[bmesh.types.BMFace]:
        """Swept circular tube along a 3D car-floor polyline."""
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
                u = (prev_u - t * prev_u.dot(t))
                u = u.normalized() if u.length > 1e-6 else t.cross(Vector((0.0, 1.0, 0.0))).normalized()
            v = t.cross(u).normalized()
            prev_u = u
            r = rad_list[i]
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                q = pv + (u * math.cos(a) + v * math.sin(a)) * r
                ring.append((q.x, q.y, q.z))
            rings.append(ring)
        return self.loft_rings(rings, recipe, closed_ring=True, cap0=cap0, cap1=cap1, smooth=smooth)

    def rounded_box(
        self,
        center: tuple[float, float, float],
        size: tuple[float, float, float],
        recipe: str,
        bevel: float = 0.006,
        segs: int = 2,
        rot_euler_car: tuple[float, float, float] | None = None,
        smooth: bool = True,
    ) -> None:
        """Create a bevelled/rolled-edge block in car-floor coordinates (never sharp box edges)."""
        mi = self.mat(recipe)
        sx, sy, sz = size
        # Convert size to Blender axes: (X_bl=sx, Y_bl=sz, Z_bl=sy)
        mat = Matrix.Diagonal((sx, sz, sy, 1.0))
        ret = bmesh.ops.create_cube(self.bm, size=1.0, matrix=mat)
        verts = ret["verts"]
        edges = list({e for v in verts for e in v.link_edges})
        faces = list({f for v in verts for f in v.link_faces})
        # Stamp material & smooth BEFORE bevel so Blender propagates `mi` to every shrunk & bevelled face!
        for f in faces:
            f.material_index = mi
            f.smooth = smooth
        if bevel > 0.0 and segs > 0:
            lim = min(sx, sy, sz) * 0.45
            b = min(bevel, lim)
            res = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=b,
                offset_type="OFFSET",
                segments=segs,
                profile=0.55,
                affect="EDGES",
                clamp_overlap=True,
            )
            verts = [v for v in (set(verts) | set(res.get("verts", []))) if v.is_valid]
            faces = list({f for v in verts for f in v.link_faces if f.is_valid} | {f for f in res.get("faces", []) if f.is_valid})
        if rot_euler_car is not None:
            rx, ry, rz = rot_euler_car
            # Car Euler (pitch X, yaw Y, roll Z) -> Blender Euler
            rot_m = Matrix.Rotation(-rx, 4, "X") @ Matrix.Rotation(-rz, 4, "Y") @ Matrix.Rotation(ry, 4, "Z")
            bmesh.ops.transform(self.bm, matrix=rot_m, verts=verts)
        bmesh.ops.translate(self.bm, vec=v_c2b(*center), verts=verts)
        for f in faces:
            if f.is_valid:
                f.material_index = mi
                f.smooth = smooth

    def revolved(
        self,
        profile_rz: Sequence[tuple[float, float]],
        center_car: tuple[float, float, float],
        axis_car: tuple[float, float, float],
        recipe: str,
        sides: int = 24,
        smooth: bool = True,
        closed_profile: bool = False,
    ) -> None:
        """Surface of revolution around `axis_car` passing through `center_car`.
        `profile_rz` is a list of `(radius, axial_offset)` pairs in metres.
        """
        ax = Vector(axis_car).normalized()
        ref = Vector((0.0, 1.0, 0.0)) if abs(ax.y) < 0.85 else Vector((1.0, 0.0, 0.0))
        u = ax.cross(ref).normalized()
        v = ax.cross(u).normalized()
        c = Vector(center_car)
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
        faces = self.loft_rings(rings, recipe, closed_ring=True, cap0=False, cap1=False, smooth=smooth)
        if closed_profile and faces:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)

    def rolled_panel(
        self,
        pts_2d: Sequence[tuple[float, float]],
        eval_pt: Callable[[float, float, float], tuple[float, float, float]],
        depth: float,
        roll: float,
        recipe: str,
        back_recipe: str | None = None,
        smooth: bool = True,
    ) -> None:
        """Extrude a closed 2D contour on a curved surface with a 2-step rolled edge catching highlights.
        `eval_pt(u, v, d)` maps `(u, v)` + outward offset `d` to car-floor `(x, y, z)`.
        """
        # Compute centroid in 2D for gentle inset bevel ring
        cu = sum(p[0] for p in pts_2d) / len(pts_2d)
        cv = sum(p[1] for p in pts_2d) / len(pts_2d)
        n = len(pts_2d)
        # Scale inset by roll distance relative to perimeter
        inset_ring = []
        mid_ring = []
        outer_ring = []
        back_ring = []
        for u, v in pts_2d:
            du, dv = u - cu, v - cv
            L = math.hypot(du, dv)
            s_in = max(0.05, (L - roll) / max(L, 1e-6))
            s_md = max(0.05, (L - roll * 0.35) / max(L, 1e-6))
            inset_ring.append(eval_pt(cu + du * s_in, cv + dv * s_in, depth))
            mid_ring.append(eval_pt(cu + du * s_md, cv + dv * s_md, depth - roll * 0.28))
            outer_ring.append(eval_pt(u, v, depth - roll))
            back_ring.append(eval_pt(u, v, 0.0))
        # Build front face + rolled bevel + return side
        rings = [inset_ring, mid_ring, outer_ring, back_ring]
        faces = self.loft_rings(rings, recipe, closed_ring=True, cap0=True, cap1=False, smooth=smooth)
        if back_recipe is not None:
            mi_b = self.mat(back_recipe)
            for f in faces[-n:]:
                f.material_index = mi_b
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)

    def finish(self, glb_node: str = "static", origin_car: tuple[float, float, float] | None = None,
               weighted_normals: bool = True) -> bpy.types.Object:
        """Finalize bmesh into a Blender Object with recipe materials and optional local pivot."""
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=1e-5)
        if origin_car is not None:
            pivot_bl = v_c2b(*origin_car)
            bmesh.ops.translate(self.bm, vec=-pivot_bl, verts=self.bm.verts)
        mesh = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for rec in self.mats:
            mesh.materials.append(recipe_material(rec))
        obj = bpy.data.objects.new(self.name, mesh)
        self.col.objects.link(obj)
        if origin_car is not None:
            obj.location = v_c2b(*origin_car)
        obj["ws_glb_node"] = glb_node
        if weighted_normals and len(mesh.polygons) > 0:
            mod = obj.modifiers.new("WeightedNormal", "WEIGHTED_NORMAL")
            mod.keep_sharp = False
            mod.weight = 50
        return obj
