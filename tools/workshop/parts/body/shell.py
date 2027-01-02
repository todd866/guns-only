"""Curved outer painted body panels for the Kodiak pickup (`skin` material).

Every panel evaluates the shared hull functions in `surface.py` so highlights flow
continuously from headlamp to taillamp, with rolled 4-10 mm edges and 4 mm recessed
dark shut lines.
"""

from __future__ import annotations

import math
import bpy

from .surface import (
    AXLE_F,
    AXLE_R,
    ARCH_CY,
    ARCH_R_INNER,
    ARCH_R_LIP,
    ROCKER_Y,
    BodyMesh,
    beltline_y,
    cab_tumblehome_x,
    clamp,
    flank_x,
    hood_y,
    nose_plan_z,
    rear_win_pt,
    roof_half_width,
    roof_y,
    screen_pt,
    side_win_pt,
    smoothstep,
    tail_plan_z,
)

SKIN_REC = "skin"
SHUT_REC = "rubber:#050608,0.08"
LINER_REC = "rubber:#121417,0.16"
TRIM_BLK = "plastic_hard:#16191e,0.14"
CHROME_REC = "metal_chrome:#dfe5eb,0.06"
SATIN_REC = "metal_bare:#b8c0c8,0.16"
EMBLEM_REC = "paint_satin:#dde4ec,0.08"
CAM_GLASS = "glass_dial:#090d12,0.05"


def _add_flank_panel(
    bm: BodyMesh,
    h: float,
    z0: float,
    z1: float,
    nz: int,
    ny: int,
    roll_z0: bool = True,
    roll_z1: bool = True,
    recess_in: float = 0.012,
    with_flare: bool = True,
    y_bot: float = ROCKER_Y,
) -> None:
    """Build one smooth curved side panel between z0 and z1 with crisp 5 mm dark panel gaps.
    Outer skin keeps a tight 2.5 mm roll without a glossy 90-degree return wall (which would catch
    bright white sky lines), while dark matte SHUT_REC forms the inner gap walls and cavity floor.
    """
    roll = 0.0025
    supp = 0.014
    z_list: list[tuple[float, float]] = []  # (z, x_inset)
    if roll_z0:
        z_list.append((z0, 0.0018))
        z_list.append((z0 + roll, 0.0))
        z_list.append((z0 + roll + supp, 0.0))
        za = z0 + roll + supp
    else:
        z_list.append((z0, 0.0))
        za = z0
    zb = (z1 - roll - supp) if roll_z1 else z1
    for i in range(1, nz):
        t = i / nz
        z_list.append((za + (zb - za) * t, 0.0))
    if roll_z1:
        z_list.append((z1 - roll - supp, 0.0))
        z_list.append((z1 - roll, 0.0))
        z_list.append((z1, 0.0018))
    else:
        z_list.append((z1, 0.0))

    # Y parameter stations with denser sampling around shoulder line (y=1.055) & rocker roll
    y_fracs = [0.0, 0.04, 0.12, 0.24, 0.38, 0.54, 0.68, 0.78, 0.85, 0.90, 0.95, 1.0]
    if ny <= 8:
        y_fracs = [0.0, 0.08, 0.24, 0.46, 0.68, 0.82, 0.91, 1.0]

    def _y_lo_at(z: float) -> float:
        y_lo = y_bot
        for az in (AXLE_F, AXLE_R):
            dz = abs(z - az)
            if dz < ARCH_R_LIP:
                y_arch = ARCH_CY + math.sqrt(max(0.0, ARCH_R_LIP * ARCH_R_LIP - dz * dz))
                y_lo = max(y_lo, y_arch)
        return y_lo

    pts: list[list[tuple[float, float, float]]] = []
    for z, inset in z_list:
        y_top = beltline_y(z)
        y_lo = _y_lo_at(z)
        row = []
        for f in y_fracs:
            y = y_lo + (y_top - y_lo) * f
            x = flank_x(y, z, with_flare=with_flare) - inset
            if f == 0.0 and y_lo <= y_bot + 0.005:
                x -= 0.014
            row.append((h * x, y, z))
        pts.append(row)

    bm.grid(pts, SKIN_REC, smooth=True, out_dir_car=(h, 0.0, 0.0))

    # Crisp dark matte shut-line return walls + 5 mm recessed cavity floor (never a white specular line!)
    for do_roll, z_edge, z_dir in ((roll_z0, z0, -1.0), (roll_z1, z1, 1.0)):
        if not do_roll:
            continue
        y_top = beltline_y(z_edge)
        y_lo = _y_lo_at(z_edge)
        wall_pts = []
        for x_in in (0.0018, recess_in):
            row = []
            for f in y_fracs:
                y = y_lo + (y_top - y_lo) * f
                x = flank_x(y, z_edge, with_flare=with_flare) - x_in
                row.append((h * x, y, z_edge))
            wall_pts.append(row)
        bm.grid(wall_pts, SHUT_REC, smooth=False, out_dir_car=(0.0, 0.0, z_dir))

    if roll_z0:
        sh_pts = []
        for dz_off in (-0.006, 0.001):
            z = z0 + dz_off
            y_top = beltline_y(z)
            y_lo = _y_lo_at(z)
            row = []
            for f in y_fracs:
                y = y_lo + (y_top - y_lo) * f
                x = flank_x(y, z, with_flare=with_flare) - recess_in + 0.001
                row.append((h * x, y, z))
            sh_pts.append(row)
        bm.grid(sh_pts, SHUT_REC, smooth=False, out_dir_car=(h, 0.0, 0.0))


def _add_wheel_arch_lip_and_liner(bm: BodyMesh, h: float, az: float, lod: str) -> None:
    """Flared wheel arch rolled lip + deep dark wheelhouse tub lining."""
    n_arc = 22 if lod == "full" else (14 if lod == "tv" else 10)
    a0, a1 = -0.02, math.pi + 0.02

    # 1. Rolled outer flare lip turning inward to the dark wheelhouse opening
    lip_rings: list[list[tuple[float, float, float]]] = []
    for r_off, dx_off, rec in (
        (ARCH_R_LIP, 0.0, SKIN_REC),
        (ARCH_R_INNER + 0.015, 0.004, SKIN_REC),
        (ARCH_R_INNER, -0.012, SKIN_REC),
        (ARCH_R_INNER - 0.004, -0.045, LINER_REC),
    ):
        row = []
        for i in range(n_arc + 1):
            ang = a0 + (a1 - a0) * i / n_arc
            y = max(ROCKER_Y - 0.002, ARCH_CY + r_off * math.sin(ang))
            z = az - r_off * math.cos(ang)
            x = flank_x(y, z, with_flare=True) + dx_off
            row.append((h * x, y, z))
        lip_rings.append(row)
    bm.grid(lip_rings[:3], SKIN_REC, smooth=True, out_dir_car=(h, 0.2, 0.0))
    bm.grid(lip_rings[2:], LINER_REC, smooth=True, out_hint_car=(0.0, ARCH_CY, az))

    # 2. Deep dark wheelhouse liner arch + inner backing wall (closes wheel well completely)
    inner_x = 0.54 if az < 0 else 0.56
    liner_pts: list[list[tuple[float, float, float]]] = []
    for x_abs in (inner_x, 0.94):
        row = []
        for i in range(n_arc + 1):
            ang = a0 + (a1 - a0) * i / n_arc
            y = max(ROCKER_Y - 0.012, ARCH_CY + (ARCH_R_INNER - 0.008) * math.sin(ang))
            z = az - (ARCH_R_INNER - 0.008) * math.cos(ang)
            row.append((h * x_abs, y, z))
        liner_pts.append(row)
    bm.grid(liner_pts, LINER_REC, smooth=True, out_hint_car=(h * 0.85, ARCH_CY - 0.1, az))

    fan_pts = [
        [(h * inner_x, ARCH_CY + 0.08, az) for _ in range(n_arc + 1)],
        liner_pts[0],
    ]
    bm.grid(fan_pts, LINER_REC, smooth=False, out_dir_car=(h, 0.0, 0.0))


def _add_door_handle(bm: BodyMesh, h: float, z_center: float, y_center: float, keyhole: bool) -> None:
    """Sculpted exterior door handle sitting inside a recessed oval finger cup."""
    # Recessed dark oval cup flush to flank surface
    n = 14
    rx, ry = 0.092, 0.044
    outer_ring, inner_ring, cup_back = [], [], []
    for i in range(n):
        a = 2.0 * math.pi * i / n
        dz = rx * math.cos(a)
        dy = ry * math.sin(a)
        z = z_center + dz
        y = y_center + dy
        x0 = flank_x(y, z, with_flare=False)
        outer_ring.append((h * (x0 + 0.002), y, z))
        inner_ring.append((h * (x0 + 0.005), y_center + dy * 0.86, z_center + dz * 0.88))
        cup_back.append((h * (x0 - 0.016), y_center + dy * 0.68, z_center + dz * 0.72))
    bm.loft_rings([outer_ring, inner_ring, cup_back], TRIM_BLK, closed_ring=True, cap0=False, cap1=True, smooth=True)

    # Sculpted curved pull handle bar spanning across the cup
    bar_pts = []
    for k in range(7):
        t = k / 6.0
        z = z_center - 0.072 + 0.144 * t
        x0 = flank_x(y_center, z, with_flare=False)
        bow = math.sin(math.pi * t) * 0.022
        bar_pts.append((h * (x0 + 0.003 + bow), y_center + 0.003, z))
    bm.tube(bar_pts, [0.009, 0.011, 0.012, 0.012, 0.012, 0.011, 0.009], SKIN_REC, sides=8, cap0=True, cap1=True, smooth=True)

    if keyhole:
        zk = z_center - 0.068
        xk = flank_x(y_center, zk, with_flare=False)
        bm.tube([(h * (xk - 0.002), y_center, zk), (h * (xk + 0.008), y_center, zk)], [0.0085, 0.0075], CHROME_REC, sides=10)


def _add_fuel_door(bm: BodyMesh, lod: str) -> None:
    """Flush curved fuel filler door on left bed flank with 4 mm recessed dark shut line & finger notch."""
    h = -1.0  # driver side (-X)
    zc, yc = -1.165, 0.885
    rz, ry = 0.088, 0.082
    n = 20 if lod == "full" else 12
    # Rounded-square superellipse contour
    pts_2d = []
    for i in range(n):
        a = 2.0 * math.pi * i / n
        ca, sa = math.cos(a), math.sin(a)
        sz = math.copysign(abs(ca) ** 0.55, ca) * rz
        sy = math.copysign(abs(sa) ** 0.55, sa) * ry
        pts_2d.append((zc + sz, yc + sy))

    # Dark 4 mm recessed surround ring (hollow groove tucked cleanly behind door skin, cap1=False!)
    gro_out, gro_in = [], []
    for z, y in pts_2d:
        x0 = flank_x(y, z, with_flare=False)
        gro_out.append((h * (x0 + 0.002), y, z))
        gro_in.append((h * (x0 - 0.012), y, z))
    bm.loft_rings([gro_out, gro_in], SHUT_REC, closed_ring=True, cap0=False, cap1=False, smooth=False)

    # Flush curved Pacific Blue door skin sitting cleanly proud inside the 4 mm gap
    door_outer, door_bevel, door_inner = [], [], []
    for z, y in pts_2d:
        dz, dy = (z - zc) * 0.93, (y - yc) * 0.93
        z1, y1 = zc + dz, yc + dy
        x1 = flank_x(y1, z1, with_flare=False)
        door_outer.append((h * (x1 - 0.006), y1, z1))
        z2, y2 = zc + dz * 0.92, yc + dy * 0.92
        x2 = flank_x(y2, z2, with_flare=False)
        door_bevel.append((h * (x2 + 0.003), y2, z2))
        z3, y3 = zc + dz * 0.80, yc + dy * 0.80
        x3 = flank_x(y3, z3, with_flare=False)
        door_inner.append((h * (x3 + 0.004), y3, z3))
    bm.loft_rings([door_outer, door_bevel, door_inner], SKIN_REC, closed_ring=True, cap0=False, cap1=True, smooth=True)

    # Small recessed finger notch at rear edge of fuel door
    zn = zc - rz * 0.84
    xn = flank_x(yc, zn, with_flare=False)
    bm.rounded_box((h * (xn + 0.001), yc, zn), (0.008, 0.028, 0.012), SHUT_REC, bevel=0.002, segs=1)


def _add_tailgate(bm: BodyMesh, lod: str) -> None:
    """Sculpted pressed tailgate with clean 5 mm dark shut lines, horizontal stiffening pressing,
    molded top cap, recessed handle cup + pull latch + backup camera, and one-piece raised KODIAK plates.
    """
    half_w = 0.816
    y_bot, y_top = 0.650, 1.170
    nx = 18 if lod == "full" else (12 if lod == "tv" else 8)

    # Dark recessed tailgate perimeter cavity (strictly inside curved tg_z so zero poke-through!)
    bm.rounded_box((0.0, 0.908, -3.032), (1.664, 0.540, 0.030), SHUT_REC, bevel=0.003, segs=1)

    # Pressed tailgate outer skin profile: gentle vertical crown + crisp horizontal stiffening recess!
    def tg_z(x: float, y: float) -> float:
        base = tail_plan_z(x)
        # Gentle vertical belly crown
        yn = (y - 0.91) / 0.26
        crown = -0.015 * (1.0 - clamp(yn * yn, 0.0, 1.0))
        # Upper character shoulder bevel at y = 1.11..1.17 (catches bright sky line!)
        top_roll = 0.010 * smoothstep(1.11, 1.17, y)
        # Wide pressed horizontal stiffening recess across lower tailgate (y = 0.72..0.82, |x| < 0.74)
        wx = 1.0 - smoothstep(0.68, 0.745, abs(x))
        wy = smoothstep(0.715, 0.745, y) * (1.0 - smoothstep(0.795, 0.825, y))
        pressing = 0.012 * wx * wy
        # Upper bevel lip right above KODIAK letters (y = 1.01..1.05)
        lip_u = smoothstep(1.015, 1.042, y) * (1.0 - smoothstep(1.055, 1.085, y)) * (1.0 - smoothstep(0.70, 0.77, abs(x)))
        upper_crease = -0.006 * lip_u
        return base + crown + top_roll + pressing + upper_crease

    # Build tailgate skin with tight 3 mm perimeter edges (no wide clearcoat bevel flashing white!)
    roll = 0.003
    x_list = [(-half_w, 0.002), (-half_w + roll, 0.0)]
    for i in range(1, nx):
        t = i / nx
        x = (-half_w + roll) + (2.0 * (half_w - roll)) * t
        x_list.append((x, 0.0))
    x_list.extend([(half_w - roll, 0.0), (half_w, 0.002)])

    y_list = [(y_bot, 0.002), (y_bot + roll, 0.0)]
    y_stations = [0.685, 0.715, 0.745, 0.770, 0.795, 0.825, 0.880, 0.950, 1.015, 1.045, 1.085, 1.130, y_top - roll]
    for ys in y_stations:
        y_list.append((ys, 0.0))
    y_list.extend([(y_top, 0.003)])

    tg_pts: list[list[tuple[float, float, float]]] = []
    for x, dx_in in x_list:
        row = []
        for y, dy_in in y_list:
            z = tg_z(x, y) + max(dx_in, dy_in)
            row.append((x, y, z))
        tg_pts.append(row)
    bm.grid(tg_pts, SKIN_REC, smooth=True, out_dir_car=(0.0, 0.0, -1.0))

    # Dark matte perimeter return edges around tailgate (left, right, bottom)
    for h_e in (-1.0, 1.0):
        xe = h_e * half_w
        ew = [[(xe, y, tg_z(xe, y) + 0.002) for y, _ in y_list], [(xe, y, tg_z(xe, y) + 0.016) for y, _ in y_list]]
        bm.grid(ew, SHUT_REC, smooth=False, out_dir_car=(h_e, 0.0, 0.0))

    # Inner tailgate face (facing into the bed, ribbed black liner finish)
    bm.rounded_box((0.0, 0.910, -3.012), (1.62, 0.50, 0.030), LINER_REC, bevel=0.005, segs=1)

    # Molded black textured top tailgate protector cap
    cap_pts = []
    for i in range(13):
        x = -half_w + 2.0 * half_w * i / 12.0
        zc = tail_plan_z(x)
        ring = [
            (x, 1.152, zc - 0.014),
            (x, 1.178, zc - 0.012),
            (x, 1.194, zc + 0.004),
            (x, 1.194, zc + 0.078),
            (x, 1.172, zc + 0.088),
            (x, 1.152, zc + 0.082),
        ]
        cap_pts.append(ring)
    bm.loft_rings(cap_pts, TRIM_BLK, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Subtle satin-chrome trim strip along the upper edge of the lower tailgate recess
    bm.rounded_box((0.0, 0.818, tg_z(0.0, 0.818) - 0.002), (1.38, 0.011, 0.006), SATIN_REC, bevel=0.002, segs=1)

    # Recessed tailgate handle bezel + sculpted pull handle + lock cylinder + backup camera!
    zh = tg_z(0.0, 1.078)
    bm.rounded_box((0.0, 1.078, zh - 0.006), (0.310, 0.098, 0.022), TRIM_BLK, bevel=0.008, segs=2)
    bm.rounded_box((0.0, 1.068, zh - 0.016), (0.242, 0.052, 0.006), SHUT_REC, bevel=0.002, segs=1)
    bm.rounded_box((0.0, 1.094, zh - 0.021), (0.232, 0.030, 0.020), SATIN_REC, bevel=0.005, segs=2)
    bm.tube([(0.128, 1.078, zh - 0.012), (0.128, 1.078, zh - 0.021)], [0.010, 0.009], CHROME_REC, sides=12)
    bm.tube([(-0.072, 1.050, zh - 0.012), (-0.072, 1.050, zh - 0.025)], [0.012, 0.0095], TRIM_BLK, sides=12)
    bm.tube([(-0.072, 1.050, zh - 0.023), (-0.072, 1.050, zh - 0.028)], [0.0065, 0.0050], CAM_GLASS, sides=10)

    # One raised bevelled satin-chrome plate per letter for "K O D I A K"
    _add_kodiak_letters(bm, tg_z)


def _add_kodiak_letters(bm: BodyMesh, tg_z) -> None:
    """Build one clean, continuous raised bevelled emblem plate per letter ('K O D I A K')
    using Blender's true 2D vector typography extruded cleanly onto the curved tailgate skin.
    """
    import bmesh
    from pathlib import Path

    font_path = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")
    vfont = bpy.data.fonts.load(str(font_path), check_existing=True) if font_path.is_file() else None

    y_bot = 0.870
    letter_size = 0.146   # ~106 mm cap height in DejaVuSans-Bold
    pitch = 0.196
    thick = 0.0085        # 8.5 mm proud raised plate
    bevel = 0.0014        # crisp 1.4 mm chamfered front edge
    mi_face = bm.mat(EMBLEM_REC)
    mi_side = bm.mat(TRIM_BLK)

    word = "KODIAK"
    for idx, ch in enumerate(word):
        cx = (idx - 2.5) * pitch
        curve = bpy.data.curves.new(name=f"_kodiak_{idx}_{ch}", type="FONT")
        curve.body = ch
        if vfont is not None:
            curve.font = vfont
        curve.size = letter_size
        curve.align_x = "CENTER"
        curve.align_y = "BOTTOM"
        curve.resolution_u = 3
        curve.extrude = thick * 0.5
        curve.bevel_depth = bevel
        curve.bevel_resolution = 0

        tobj = bpy.data.objects.new(f"_kodiak_tmp_{idx}", curve)
        bpy.context.scene.collection.objects.link(tobj)
        deps = bpy.context.evaluated_depsgraph_get()
        ev = tobj.evaluated_get(deps)
        me = bpy.data.meshes.new_from_object(ev)

        # Clean up degenerate doubles from curve-to-mesh conversion
        tbm = bmesh.new()
        tbm.from_mesh(me)
        bmesh.ops.remove_doubles(tbm, verts=tbm.verts, dist=0.0004)
        bmesh.ops.triangulate(tbm, faces=tbm.faces)
        tbm.verts.ensure_lookup_table()
        tbm.faces.ensure_lookup_table()

        if len(tbm.verts) > 0:
            z_min = min(v.co.z for v in tbm.verts)
            z_max = max(v.co.z for v in tbm.verts)
            vmap: dict[int, bmesh.types.BMVert] = {}
            for v in tbm.verts:
                x_car = cx + v.co.x
                y_car = y_bot + v.co.y
                # Map local z [z_min..z_max] -> 1 mm buried inside tailgate .. `thick` proud rearward (-Z_car)
                dz = (v.co.z - z_min) / max(z_max - z_min, 1e-5)
                z_car = tg_z(x_car, y_car) + 0.0012 - dz * (thick + 0.0012)
                vmap[v.index] = bm._v((x_car, y_car, z_car))

            added_faces = []
            for f in tbm.faces:
                f_verts = [vmap[v.index] for v in f.verts]
                if len(set(f_verts)) < 3:
                    continue
                # Front-facing cap (local normal +Z) gets bright satin chrome; recessed vertical rim gets dark edge contrast!
                f.normal_update()
                is_front = f.normal.z > 0.35
                try:
                    nf = bm.bm.faces.new(list(reversed(f_verts)))
                    nf.material_index = mi_face if is_front else mi_side
                    nf.smooth = False
                    added_faces.append(nf)
                except ValueError:
                    pass
            if added_faces:
                bmesh.ops.recalc_face_normals(bm.bm, faces=added_faces)

        tbm.free()
        bpy.data.meshes.remove(me)
        bpy.data.objects.remove(tobj, do_unlink=True)
        bpy.data.curves.remove(curve)


def build_body_shell(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Build all painted outer body panels (cab, hood, fenders, doors, bed flanks, tailgate)."""
    bm = BodyMesh("body_shell", lod=lod, collection=collection)
    nz_bed = 18 if lod == "full" else (12 if lod == "tv" else 8)
    nz_door = 10 if lod == "full" else 6
    ny = 12 if lod == "full" else 8

    # ---- 1. Left & right flanks: front fender, front door, rear ext-cab door, cab corner, bed flank ----
    for h in (-1.0, 1.0):
        # Front fender (z: +0.965 .. +2.55) with fine sampling around front wheel arch flare
        _add_flank_panel(bm, h, 0.965, 2.550, nz=22 if lod == "full" else 12, ny=ny, roll_z0=True, roll_z1=False)
        # Smooth rounded front fender corner return wrapping gracefully into tall headlamp & nose fascia!
        f_wrap = []
        for y in (0.655, 0.785, 0.920, 1.045, 1.148):
            x_fl = flank_x(y, 2.550, with_flare=False)
            x_in = 0.920
            z_front = nose_plan_z(x_in) - 0.010
            f_wrap.append([
                (h * x_fl, y, 2.550),
                (h * (x_fl - 0.014), y, 2.550 + (z_front - 2.550) * 0.55),
                (h * x_in, y, z_front),
            ])
        bm.grid(f_wrap, SKIN_REC, smooth=True, out_dir_car=(h * 0.65, 0.05, 0.75))
        # Front door (z: -0.018 .. +0.960) — crisp 5 mm dark shut lines at front & B-pillar!
        _add_flank_panel(bm, h, -0.018, 0.960, nz=nz_door, ny=ny, roll_z0=True, roll_z1=True, with_flare=False)
        # Rear extended-cab door (z: -0.735 .. -0.023) — crisp 5 mm dark shut lines at B-pillar & cab rear!
        _add_flank_panel(bm, h, -0.735, -0.023, nz=max(6, nz_door - 2), ny=ny, roll_z0=True, roll_z1=True, with_flare=False)
        # Bed outer flank (z: -3.058 .. -0.785) — deep 50 mm cab-to-bed gap in between!
        _add_flank_panel(bm, h, -3.058, -0.785, nz=28 if lod == "full" else 14, ny=ny, roll_z0=True, roll_z1=True)

        # Flared wheel arch lips & wheelhouse liners (front + rear)
        _add_wheel_arch_lip_and_liner(bm, h, AXLE_F, lod)
        _add_wheel_arch_lip_and_liner(bm, h, AXLE_R, lod)

        # Exterior door handles in recessed cups on front door just ahead of B-pillar (driver side has keyhole)
        _add_door_handle(bm, h, z_center=0.125, y_center=1.005, keyhole=(h < 0))

        # Slim, high-tucked side step rail under rocker sills (~0.44-0.46 m daylight underneath!)
        bm.rounded_box((h * 0.935, 0.452, -0.08), (0.165, 0.028, 1.92), TRIM_BLK, bevel=0.008, segs=2)
        bm.rounded_box((h * 0.965, 0.468, -0.08), (0.115, 0.008, 1.80), LINER_REC, bevel=0.002, segs=1)
        bm.rounded_box((h * 1.018, 0.454, -0.08), (0.010, 0.016, 1.88), SATIN_REC, bevel=0.003, segs=1)

        # Rear bed corner return wrapping neatly around raised tail lamp pocket
        c_pts = []
        for y in (0.650, 0.780, 0.920, 1.055, 1.170):
            x_out = flank_x(y, -3.058, with_flare=False)
            z_out = -3.058
            z_tail = tail_plan_z(0.83)
            c_pts.append([
                (h * x_out, y, z_out),
                (h * (x_out - 0.018), y, z_tail + 0.014),
                (h * 0.822, y, z_tail + 0.014),
            ])
        bm.grid(c_pts, SKIN_REC, smooth=True, out_dir_car=(h * 0.3, 0.0, -1.0))

    # Left-side fuel filler door
    _add_fuel_door(bm, lod)

    # ---- 2. Level full-size pickup hood + 5 mm dark hood-to-fender shut channel + cowl vent grille ----
    nx_h = 20 if lod == "full" else (12 if lod == "tv" else 8)
    nz_h = 16 if lod == "full" else (10 if lod == "tv" else 6)
    hood_pts: list[list[tuple[float, float, float]]] = []
    for iz in range(nz_h + 1):
        tz = iz / nz_h
        z = 1.008 + (2.642 - 1.008) * tz
        w_max = flank_x(beltline_y(z), z, with_flare=False) - 0.018
        row = []
        for ix in range(nx_h + 1):
            u = -1.0 + 2.0 * ix / nx_h
            x = u * w_max
            edge_x = smoothstep(0.96, 1.0, abs(u)) * 0.005
            edge_z = (1.0 - smoothstep(0.0, 0.025, tz)) * 0.005 + smoothstep(0.97, 1.0, tz) * 0.010
            z_adj = min(z, nose_plan_z(x) - 0.006)
            y = hood_y(x, z_adj) - edge_x - edge_z
            row.append((x, y, z_adj))
        hood_pts.append(row)
    bm.grid(hood_pts, SKIN_REC, smooth=True, out_dir_car=(0.0, 1.0, 0.08))

    # Fender upper crown strips flanking the hood + dark 5 mm recessed hood-to-fender gap channel!
    for h in (-1.0, 1.0):
        f_top = []
        f_gap = []
        for iz in range(nz_h + 1):
            z = 1.008 + (2.620 - 1.008) * iz / nz_h
            y0 = beltline_y(z)
            x_out = flank_x(y0, z, with_flare=False)
            x_lip = x_out - 0.013
            x_in = x_out - 0.022
            y_lip = hood_y(x_lip, z) - 0.003
            f_top.append([(h * x_out, y0, z), (h * (x_out - 0.006), y0 + 0.003, z), (h * x_lip, y_lip, z)])
            f_gap.append([(h * x_lip, y_lip - 0.002, z), (h * x_lip, y_lip - 0.014, z), (h * x_in, y_lip - 0.014, z)])
        bm.grid(f_top, SKIN_REC, smooth=True, out_dir_car=(h * 0.3, 1.0, 0.0))
        bm.grid(f_gap, SHUT_REC, smooth=False, out_dir_car=(0.0, 1.0, 0.0))

    # Solid dark recessed cowl deck & vertical rear hood seal (closes gap under wipers from driver's seat!)
    cowl_pts = []
    for iz in range(5):
        t = iz / 4.0
        row = []
        for ix in range(13):
            u = -1.0 + 2.0 * ix / 12.0
            sx, sy, sz = screen_pt(u, 0.0)
            x = sx * (0.98 + 0.02 * t)
            if iz == 0:
                z = 1.018
                y = hood_y(x, 1.018) - 0.004
            elif iz == 1:
                z = 1.005
                y = hood_y(x, 1.008) - 0.036
            else:
                tf = (iz - 1) / 3.0
                z = 1.005 * (1.0 - tf) + (sz + 0.012) * tf
                y = (hood_y(x, 1.008) - 0.042) * (1.0 - tf) + (sy - 0.004) * tf
            row.append((x, y, z))
        cowl_pts.append(row)
    bm.grid(cowl_pts, TRIM_BLK, smooth=True, out_dir_car=(0.0, 0.85, -0.50))
    # Dark firewall bulkhead behind cowl so zero daylight or sky leaks under the wipers!
    bm.rounded_box((0.0, 1.155, 1.055), (1.76, 0.145, 0.060), SHUT_REC, bevel=0.004, segs=1)

    # ---- 3. Crowned cab roof + rain channels + A/B/C pillars + cab rear bulkhead ----
    nx_r = 18 if lod == "full" else (12 if lod == "tv" else 8)
    nz_r = 12 if lod == "full" else 7
    roof_pts: list[list[tuple[float, float, float]]] = []
    for iz in range(nz_r + 1):
        tz = iz / nz_r
        z = -0.668 + (0.402 - (-0.668)) * tz
        rw = roof_half_width(z)
        row = []
        for ix in range(nx_r + 1):
            u = -1.0 + 2.0 * ix / nx_r
            x = u * rw
            # Subtle front/rear roof header roll
            z_cur = z + (0.042 * (1.0 - u * u) if tz > 0.7 else -0.022 * (1.0 - u * u) * (1.0 - tz))
            y = roof_y(x, z) - 0.018 * (smoothstep(0.90, 1.0, tz) ** 2 + smoothstep(0.10, 0.0, tz) ** 2)
            row.append((x, y, z_cur))
        roof_pts.append(row)
    bm.grid(roof_pts, SKIN_REC, smooth=True, out_dir_car=(0.0, 1.0, 0.0))

    # Black rubber rain-channel strips recessed along both sides of the roof
    for h in (-1.0, 1.0):
        ch_path = []
        for i in range(9):
            z = -0.64 + 1.00 * i / 8.0
            x = h * (roof_half_width(z) * 0.90)
            ch_path.append((x, roof_y(x, z) + 0.002, z))
        bm.tube(ch_path, 0.007, TRIM_BLK, sides=6, cap0=True, cap1=True, smooth=True)

    # Sculpted A-pillars, B-pillars, C-pillars, and roof cant rails
    for h in (-1.0, 1.0):
        # A-pillar (painted outer sweep following windscreen & side window edge, tucked cleanly into roof rail)
        a_path = []
        for i in range(8):
            t = i / 7.0
            sx, sy, sz = screen_pt(h, t)
            top_tuck = smoothstep(0.75, 1.0, t)
            a_path.append((sx + h * (0.016 - 0.008 * top_tuck), sy + 0.004 - 0.012 * top_tuck, sz - 0.010 - 0.010 * top_tuck))
        bm.tube(a_path, [0.036, 0.034, 0.033, 0.032, 0.031, 0.030, 0.028, 0.026], SKIN_REC, sides=10, cap0=True, cap1=True, smooth=True)

        # Roof side cant rail (joins A-pillar top to C-pillar top cleanly with substantial pickup cab thickness!)
        rail_path = []
        for i in range(7):
            z = -0.645 + (0.395 - (-0.645)) * i / 6.0
            rw = roof_half_width(z)
            rail_path.append((h * (rw + 0.008), roof_y(rw, z) - 0.014, z))
        bm.tube(rail_path, 0.036, SKIN_REC, sides=10, cap0=True, cap1=True, smooth=True)

        # B-pillar (satin-black flush pillar between front & rear side windows!)
        b_pts = []
        for it in range(7):
            t = it / 6.0
            y = 1.150 + 0.675 * t
            w = cab_tumblehome_x(y, -0.020)
            b_pts.append([(h * (w + 0.002), y, -0.056), (h * (w + 0.003), y, 0.012)])
        bm.grid(b_pts, TRIM_BLK, smooth=True, out_dir_car=(h, 0.1, 0.0))

        # C-pillar / sculpted rear cab corner (smooth painted surface curving from rear side window around to rear window!)
        c_grid = []
        for it in range(9):
            t = it / 8.0
            y = 1.150 + 0.680 * t
            # Sweep smoothly from rear edge of side window around the cab corner to edge of rear window
            sx_w, sy_w, sz_w = side_win_pt(h, False, 0.0, t)
            rx_w, ry_w, rz_w = rear_win_pt(h, t)
            # Corner control point wrapping smoothly outside both windows
            cx_m = h * (cab_tumblehome_x(y, -0.71) + 0.006)
            cz_m = min(sz_w, rz_w) - 0.020
            row = [
                (sx_w + h * 0.012, y, sz_w + 0.018),
                (cx_m, y, (sz_w + cz_m) * 0.5),
                (cx_m - h * 0.025, y, cz_m),
                (rx_w + h * 0.045, y, rz_w - 0.010),
                (rx_w, y, rz_w + 0.005),
            ]
            c_grid.append(row)
        bm.grid(c_grid, SKIN_REC, smooth=True, out_dir_car=(h * 0.6, 0.1, -0.8))

    # Rear cab bulkhead below rear window (facing bed gap) + dark cab-to-bed recess backing
    rear_cab = []
    for iy in range(6):
        y = 0.50 + (1.185 - 0.50) * iy / 5.0
        row = []
        for ix in range(11):
            u = -1.0 + 2.0 * ix / 10.0
            w = flank_x(min(y, 1.15), -0.738, with_flare=False) - 0.012
            row.append((u * w, y, -0.738 - 0.014 * (1.0 - u * u)))
        rear_cab.append(row)
    bm.grid(rear_cab, SKIN_REC, smooth=True, out_dir_car=(0.0, 0.0, -1.0))

    # Upper cab rear header above rear window (holds third brake lamp cleanly)
    hdr_pts = []
    for it in range(4):
        t = it / 3.0
        row = []
        for ix in range(13):
            u = -1.0 + 2.0 * ix / 12.0
            rx, ry, rz = rear_win_pt(u, 1.0)
            rw = roof_half_width(-0.665)
            x = rx * (1.0 - t) + (u * rw) * t
            y = (ry - 0.004) * (1.0 - t) + roof_y(u * rw, -0.665) * t
            z = (rz - 0.010) * (1.0 - t) + (-0.665 - 0.018 * (1.0 - u * u)) * t
            row.append((x, y, z))
        hdr_pts.append(row)
    bm.grid(hdr_pts, SKIN_REC, smooth=True, out_dir_car=(0.0, 0.35, -1.0))

    # Upper front roof header brow joining windscreen top seal seamlessly into the crowned roof!
    fhdr_pts = []
    for it in range(4):
        t = it / 3.0
        row = []
        for ix in range(13):
            u = -1.0 + 2.0 * ix / 12.0
            sx, sy, sz = screen_pt(u, 1.0)
            rw = roof_half_width(0.395)
            rx = u * rw
            ry = roof_y(rx, 0.395)
            rz = 0.395 + 0.042 * (1.0 - u * u)
            x = sx * (1.0 - t) + rx * t
            y = (sy - 0.006) * (1.0 - t) + ry * t + 0.006 * math.sin(math.pi * t)
            z = (sz - 0.002) * (1.0 - t) + rz * t
            row.append((x, y, z))
        fhdr_pts.append(row)
    bm.grid(fhdr_pts, SKIN_REC, smooth=True, out_dir_car=(0.0, 0.75, 0.65))

    # Front bed bulkhead outer skin (facing cab gap at z = -0.785)
    bm.rounded_box((0.0, 0.84, -0.805), (1.84, 0.62, 0.040), SKIN_REC, bevel=0.008, segs=1)
    # Dark shadow core in the cab-to-bed gap extending down to sill so no daylight leaks through
    bm.rounded_box((0.0, 0.70, -0.762), (1.76, 0.66, 0.044), SHUT_REC, bevel=0.004, segs=1)

    # Lower sill / floor pan closure under cab & nose (tucked cleanly above 0.468 m sills!)
    bm.rounded_box((0.0, 0.51, 0.08), (1.70, 0.10, 1.98), LINER_REC, bevel=0.010, segs=1)

    # ---- 4. Pressed tailgate + KODIAK lettering + handle + camera ----
    _add_tailgate(bm, lod)

    return [bm.finish(glb_node="body_shell")]
