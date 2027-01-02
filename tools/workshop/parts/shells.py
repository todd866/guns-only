"""Parametric vehicle cab / cockpit structural shells for workshop layouts.

Each shell builder returns a list of Blender mesh objects in Blender axes relative
to the design eye `(0, 0, 0)` (+X left, -Y forward, +Z up), carrying recipe material names
and `ws_glb_node` tags (`static` or `canopy_glass`).
"""

from __future__ import annotations

import math
from typing import Callable

import bpy
from mathutils import Matrix, Vector

from .common import MM, PartBuilder, ensure_collection, set_role


def _pickup_car_to_bl(xc: float, yc: float, zc: float) -> tuple[float, float, float]:
    """Pickup car-floor axes (+X right, +Y up, +Z forward) -> Blender eye-relative (+X left, -Y fwd, +Z up).
    Driver eye is at (-0.40, 1.46, -0.22) in car-floor axes (core/crates/guns-app/src/wheels/mod.rs).
    """
    return (-xc - 0.40, -(zc + 0.22), yc - 1.46)


def _truck_screen_car(u: float, t: float) -> tuple[float, float, float]:
    """Exact windscreen surface from core/crates/guns-models/src/living/driven.rs (`truck_screen`)."""
    bow = 1.0 - u * u
    return (u * (0.86 - 0.17 * t), 1.15 + 0.64 * t, 1.0 - 0.62 * t + bow * (0.084 - 0.051 * t))


def _truck_side_car(h: float, front: bool, u: float, t: float) -> tuple[float, float, float]:
    """Exact side window surface from core/crates/guns-models/src/living/driven.rs (`truck_side`)."""
    if front:
        rear, end, top_rear, top_end = -0.018, 1.0, -0.018, 0.374
    else:
        rear, end, top_rear, top_end = -0.705, -0.018, -0.61, -0.018
    width = 0.90 - t * 0.19 + 0.04 * t * (1.0 - t)
    z = (rear + (end - rear) * u) * (1.0 - t) + (top_rear + (top_end - top_rear) * u) * t
    return (width * h, 1.148 + 0.64 * t, z)


def build_pickup_shell(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """1990s working pickup cab structural shell:
    - Soft grained dash with rolled padded top, French seam lip, defroster slots, and lower knee bolsters
    - Curved padded instrument binnacle hood + dark gauge recessed backplate (exact sightlines of driven.rs)
    - Center console bezel stack + under-dash HVAC ducting
    - Slim A-pillars (preserving exact sightlines), B-pillars, C-pillars, roof header & cloth headliner, dome light
    - Floor pan, raised transmission tunnel, firewall, kick panels, lower doors & rear cab wall
    - Curved windscreen, side windows, and rear sliding window (`canopy_glass`) for a closed cabin shell
    """
    col = collection or ensure_collection("Shell")
    c2b = _pickup_car_to_bl
    pb = PartBuilder(lod)

    # Classic 1990s Alaska working pickup two-tone palette:
    # Dark charcoal anti-glare upper dash pad & binnacle hood, warm saddle-tan lower dash fascia & knee bolsters,
    # light warm stone A/B/C pillars, parchment headliner, and crisp chrome trim accents.
    dash_top_rec = "vinyl_coaming:#282a2f,0.38"
    dash_face_rec = "plastic_soft:#96836c,0.32"
    dash_dark_rec = "plastic_hard:#24272c,0.28"
    trim_chrome_rec = "metal_chrome:#cfd5db,0.10"
    leather_trim_rec = "leather:#633c23,0.38"

    # 1. Main dashboard body + rolled padded soft-vinyl upper crash pad (X_car: -0.875 .. +0.875).
    # Split profile so upper dash pad is dark charcoal anti-glare vinyl while lower dash is warm saddle-tan!
    dash_upper_profile = [
        (1.074, 0.578),  # front brow lower edge (meets chrome seam strip)
        (1.088, 0.592),  # front brow roll
        (1.104, 0.625),  # top roll shoulder
        (1.116, 0.720),  # flat soft top mid
        (1.132, 0.870),  # approaching scuttle
        (1.146, 1.005),  # base of windscreen
        (1.060, 1.020),  # close behind cowl
    ]
    dash_lower_profile = [
        (0.810, 0.960),  # firewall bottom
        (0.825, 0.665),  # lower knee bolster underlip
        (0.865, 0.600),  # lower fascia
        (0.960, 0.578),  # mid fascia face
        (1.074, 0.578),  # upper fascia lip under brow
        (1.060, 1.020),  # back closure
    ]
    n_x = 18 if lod == "full" else 10
    upper_rings, lower_rings = [], []
    for i in range(n_x + 1):
        u = -1.0 + 2.0 * i / n_x
        xc = u * 0.875
        bow = (1.0 - u * u) * 0.042
        upper_rings.append([c2b(xc, yc, zc + (bow if zc > 0.75 else bow * 0.25)) for yc, zc in dash_upper_profile])
        lower_rings.append([c2b(xc, yc, zc + (bow if zc > 0.75 else bow * 0.25)) for yc, zc in dash_lower_profile])
    pb.loft(upper_rings, dash_top_rec, closed_ring=True, cap0=True, cap1=True, smooth=True)
    pb.loft(lower_rings, dash_face_rec, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Warm lower fascia face panel + crisp dark horizontal reveal + slim chrome accent strip separating the two tones.
    p_mid = c2b(0.0, 0.962, 0.572)
    pb.box(p_mid, (1.72, 0.022, 0.214), dash_face_rec, bevel=0.004, segs=2)
    # Recessed 2 mm dark seam line + bright slim chrome bead separating dark top pad from warm tan lower dash.
    pb.box(c2b(0.0, 1.075, 0.576), (1.74, 0.012, 0.006), "rubber:#141618", bevel=0.001, segs=1)
    pb.box(c2b(0.0, 1.068, 0.569), (1.73, 0.008, 0.007), trim_chrome_rec, bevel=0.0015, segs=1)
    # Subtle stitched French seam bead running across the front brow of the dark dash pad.
    if lod == "full":
        for i in range(96):
            xc = -0.84 + 1.68 * i / 95.0
            if -0.65 < xc < -0.15:
                continue  # covered by instrument hood
            pb.box(c2b(xc, 1.093, 0.591), (0.0055, 0.0020, 0.0018), "lettering:#8a7f70", bevel=0.0003, segs=1)

    # Passenger-side warm saddle-leather trim band framed by slim bright chrome rails.
    pb.box(c2b(0.43, 1.028, 0.566), (0.52, 0.022, 0.068), leather_trim_rec, bevel=0.004, segs=2)
    pb.box(c2b(0.43, 1.064, 0.560), (0.53, 0.010, 0.008), trim_chrome_rec, bevel=0.002, segs=1)
    pb.box(c2b(0.43, 0.990, 0.560), (0.53, 0.010, 0.008), trim_chrome_rec, bevel=0.002, segs=1)

    # Defroster vent slots recessed along top of dash near windscreen base.
    for xc in (-0.42, 0.42):
        pb.box(c2b(xc, 1.136, 0.935), (0.42, 0.036, 0.008), "rubber:#15171a", bevel=0.001, segs=1)
        n_sl = 8 if lod == "full" else 4
        for k in range(n_sl):
            sx = xc - 0.18 + 0.36 * k / max(1, n_sl - 1)
            pb.box(c2b(sx, 1.139, 0.935), (0.010, 0.032, 0.006), dash_dark_rec, bevel=0.001, segs=1)

    # 2. Curved padded instrument binnacle hood over the driver (X_car: -0.66 .. -0.14, peak Y_car = 1.226).
    n_h = 22 if lod == "full" else 12
    hood_outer = []
    hood_inner = []
    for i in range(n_h + 1):
        t = (i / n_h) * 2.0 - 1.0  # -1..+1 across driver cluster
        shoulder = abs(t) ** 4
        xc = -0.40 + 0.258 * t
        yc = 1.226 - 0.020 * t * t - 0.118 * shoulder
        zc_front = 0.520 + 0.052 * t * t
        outer_prof = [
            (yc - 0.008, zc_front - 0.003),
            (yc + 0.002, zc_front + 0.008),
            (yc + 0.004, zc_front + 0.055),
            (max(1.116, yc - 0.016), 0.750),
            (1.124, 0.880),
        ]
        inner_prof = [
            (yc - 0.008, zc_front - 0.003),
            (yc - 0.016, zc_front + 0.010),
            (yc - 0.022, zc_front + 0.095),
            (yc - 0.026, 0.650),
        ]
        hood_outer.append([c2b(xc, py, pz) for py, pz in outer_prof])
        hood_inner.append([c2b(xc, py, pz) for py, pz in inner_prof])
    pb.loft(hood_outer, dash_top_rec, closed_ring=False, smooth=True, face_toward=c2b(-0.40, 1.80, 0.30))
    pb.loft(hood_inner, "rubber:#16181c", closed_ring=False, smooth=True, face_toward=c2b(-0.40, 0.92, 0.55))

    # Crisp chrome accent piping along the front lower lip of the instrument hood.
    lip_pts = []
    for i in range(n_h + 1):
        t = (i / n_h) * 2.0 - 1.0
        shoulder = abs(t) ** 4
        xc = -0.40 + 0.252 * t
        yc = 1.211 - 0.020 * t * t - 0.114 * shoulder
        zc = 0.517 + 0.050 * t * t
        lip_pts.append(c2b(xc, yc, zc))
    pb.tube(lip_pts, 0.0026, segs=8, recipe=trim_chrome_rec)

    # Arched dark recessed instrument cluster backplate that follows the curved hood interior cleanly!
    arch_pts_xz = []
    for i in range(n_h + 1):
        t = (i / n_h) * 2.0 - 1.0
        shoulder = abs(t) ** 4
        xc = -0.40 + 0.246 * t
        yc = 1.202 - 0.020 * t * t - 0.110 * shoulder
        bx, _, bz = c2b(xc, yc, 0.618)
        arch_pts_xz.append((bx, bz))
    bx_r, _, bz_bot = c2b(-0.40 + 0.246, 0.995, 0.618)
    bx_l, _, _ = c2b(-0.40 - 0.246, 0.995, 0.618)
    arch_pts_xz.append((bx_r, bz_bot))
    arch_pts_xz.append((bx_l, bz_bot))
    _, by_back, _ = c2b(-0.40, 1.10, 0.635)
    _, by_front, _ = c2b(-0.40, 1.10, 0.598)
    pb.prism_xz(arch_pts_xz, by_back, by_front, "paint_crinkle:#17191d,0.28", bevel=0.003, segs=1)

    # 3. Center stack bezel surround (X_car: -0.14 .. +0.16) recessed cleanly flush into warm lower dash fascia.
    pb.box(c2b(0.01, 0.942, 0.576), (0.278, 0.028, 0.305), dash_dark_rec, bevel=0.006, segs=2)
    pb.box(c2b(0.01, 1.092, 0.566), (0.276, 0.008, 0.006), trim_chrome_rec, bevel=0.001, segs=1)
    # Lower centre knee stack descending smoothly to the transmission tunnel.
    pb.box(c2b(0.01, 0.745, 0.640), (0.256, 0.140, 0.190), dash_face_rec, bevel=0.008, segs=2)

    # 4. Lower knee bolsters & steering column mounting collar under dash (warm tan lower half).
    pb.box(c2b(-0.40, 0.855, 0.610), (0.52, 0.095, 0.145), dash_face_rec, bevel=0.008, segs=2)
    pb.box(c2b(0.47, 0.805, 0.635), (0.68, 0.110, 0.120), dash_face_rec, bevel=0.008, segs=2)
    # Steering column steel tube from firewall to shroud.
    pb.cyl(c2b(-0.40, 0.86, 0.82), c2b(-0.40, 1.04, 0.52), 0.032, 0.034, segs=16, recipe="metal_anodised:#2d3238", bevel=0.002)

    # Slim A-pillars (EXACT driven.rs sightline coords!) in warm light stone trim so they separate from dark dash top.
    pillar_rec = "plastic_soft:#9c8f7e,0.24"
    headliner_rec = "cloth_seat:#bab09e,0.22"
    for h in (-1.0, 1.0):
        pb.tube(
            [c2b(0.865 * h, 1.135, 0.985), c2b(0.775 * h, 1.465, 0.665), c2b(0.685 * h, 1.790, 0.345)],
            [0.034, 0.031, 0.029],
            segs=14,
            recipe=pillar_rec,
        )
        pb.tube([c2b(0.845 * h, 1.15, 0.995), c2b(0.675 * h, 1.78, 0.365)], 0.012, segs=8, recipe="rubber:#191b1f")

    dash_obj = pb.build("dash_coaming", collection=col)
    dash_obj["ws_glb_node"] = "dash_coaming"

    # 5. Cab floor pan, transmission tunnel, firewall, B/C pillars, rear wall & headliner (LOW UV density background shell).
    rb = PartBuilder(lod)
    floor_rec = "carpet:#3f3832,0.48"
    rb.box(c2b(0.0, 0.548, 0.14), (1.80, 1.76, 0.028), floor_rec, bevel=0.004, segs=1)
    tun_prof = [(-0.22, 0.56), (-0.15, 0.70), (0.15, 0.70), (0.22, 0.56)]
    tun_rings = [[c2b(xc, yc, zc) for xc, yc in tun_prof] for zc in (-0.72, 0.05, 0.68, 0.96)]
    rb.loft(tun_rings, floor_rec, closed_ring=False, cap0=True, cap1=True, smooth=True)
    rb.box(c2b(0.0, 0.84, 0.985), (1.80, 0.035, 0.62), "rubber:#1e2024,0.35", bevel=0.004, segs=1)
    for h in (-1.0, 1.0):
        rb.box(c2b(0.86 * h, 0.585, 0.12), (0.095, 1.72, 0.055), "plastic_hard:#282c31,0.45", bevel=0.006, segs=2)
        rb.box(c2b(0.87 * h, 0.75, 0.80), (0.038, 0.36, 0.36), "plastic_soft:#7e6e5c,0.40", bevel=0.005, segs=1)
        rb.box(c2b(0.905 * h, 0.86, 0.13), (0.026, 1.72, 0.62), "paint_satin:#24485c,0.2", bevel=0.004, segs=1)
        # B-pillar, C-pillar & upper roof cant rail.
        rb.tube([c2b(0.895 * h, 1.14, -0.02), c2b(0.715 * h, 1.79, -0.02)], [0.036, 0.032], segs=12, recipe=pillar_rec)
        rb.tube([c2b(0.885 * h, 1.14, -0.71), c2b(0.705 * h, 1.79, -0.60)], [0.052, 0.044], segs=12, recipe=pillar_rec)
        rb.tube([c2b(0.688 * h, 1.775, 0.355), c2b(0.700 * h, 1.785, -0.02), c2b(0.695 * h, 1.775, -0.605)], 0.028, segs=12, recipe=headliner_rec)

    # Windscreen upper header bar & curved cloth headliner roof panel.
    rb.box(c2b(0.0, 1.772, 0.358), (1.42, 0.068, 0.052), headliner_rec, bevel=0.012, segs=2)
    rb.box(c2b(0.0, 1.775, -0.612), (1.42, 0.062, 0.052), headliner_rec, bevel=0.010, segs=2)
    roof_rings = []
    for j in range(5):
        zc = -0.62 + 0.99 * j / 4.0
        row = []
        for i in range(9):
            u = -1.0 + 2.0 * i / 8.0
            crown = (1.0 - u * u) * 0.026
            row.append(c2b(u * 0.715, 1.782 + crown, zc))
        roof_rings.append(row)
    rb.loft(roof_rings, headliner_rec, closed_ring=False, smooth=True, face_toward=c2b(0.0, 1.15, -0.10))
    rb.box(c2b(0.0, 1.796, -0.08), (0.145, 0.082, 0.018), "plastic_hard:#6c655c", bevel=0.004, segs=2)
    rb.box(c2b(0.0, 1.786, -0.08), (0.112, 0.056, 0.009), "lamp:#ece4cc", bevel=0.002, segs=1)

    # Rear cab wall below rear window + sliding rear window frame rails.
    rb.box(c2b(0.0, 0.85, -0.730), (1.80, 0.036, 0.62), "cloth_seat:#6b5f52,0.35", bevel=0.005, segs=1)
    rb.box(c2b(0.0, 1.158, -0.728), (1.72, 0.032, 0.028), "rubber:#1a1c20", bevel=0.004, segs=1)
    for rx in (-0.212, 0.212):
        rb.tube([c2b(rx, 1.16, -0.735), c2b(rx, 1.78, -0.635)], 0.011, segs=8, recipe="rubber:#1b1d21")

    rear_obj = rb.build("cab_floor_rear", collection=col)
    rear_obj["ws_glb_node"] = "floor_rear"

    # 9. Glazing (`canopy_glass`) matching exact driven.rs windscreen, side windows & rear window.
    gb = PartBuilder(lod)
    # Windscreen (bowed).
    nu_w = 12 if lod == "full" else 8
    nv_w = 6 if lod == "full" else 4
    w_rings = []
    for j in range(nv_w + 1):
        t = j / nv_w
        row = [c2b(*_truck_screen_car(-1.0 + 2.0 * i / nu_w, t)) for i in range(nu_w + 1)]
        w_rings.append(row)
    gb.loft(w_rings, "glass_screen", closed_ring=False, smooth=True, face_toward=c2b(0.0, 1.35, -0.15))

    # Rear window.
    r_rings = []
    for j in range(4):
        t = j / 3.0
        row = []
        for i in range(9):
            u = -1.0 + 2.0 * i / 8.0
            row.append(c2b(u * (0.86 - 0.17 * t), 1.16 + 0.63 * t, -0.73 + 0.10 * t - 0.025 * (1.0 - u * u)))
        r_rings.append(row)
    gb.loft(r_rings, "glass_screen", closed_ring=False, smooth=True, face_toward=c2b(0.0, 1.35, 0.0))

    # Side windows (front & rear quarter panes).
    for h in (-1.0, 1.0):
        for front in (False, True):
            s_rings = []
            for j in range(5):
                t = j / 4.0
                s_rings.append([c2b(*_truck_side_car(h, front, u, t)) for u in (0.0, 1.0)])
            gb.loft(s_rings, "glass_screen", closed_ring=False, smooth=True, face_toward=c2b(0.0, 1.35, 0.10))

    glass_obj = gb.build("pickup_glass", collection=col, weighted=False)
    set_role(glass_obj, "glass")
    glass_obj["ws_glb_node"] = "canopy_glass"

    return [dash_obj, rear_obj, glass_obj]


SHELLS: dict[str, Callable[..., list[bpy.types.Object]]] = {
    "pickup": build_pickup_shell,
}


def build_shell(name: str, lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    fn = SHELLS.get(name)
    if fn is None:
        raise KeyError(f"Unknown shell '{name}'. Available: {', '.join(sorted(SHELLS))}")
    return fn(lod=lod, collection=collection)
