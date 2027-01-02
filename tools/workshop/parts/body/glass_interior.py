"""Cab glazing, EPDM rubber seals around all glass, sliding rear window, and exterior-visible cabin interior.

- `cab_glass` (`canopy_glass` material): windscreen, front/rear side windows, sliding rear window.
  Hidden automatically when the camera sits inside the cab (where `pickup_cab.glb` owns the view).
- `cab_seals`: black rubber weatherstrips & frit borders + rear slider tracks + center latch.
- `cab_interior`: clean, sculpted two-tone interior matching `pickup_cab` (charcoal dash pad,
  saddle-tan lower dash, bucket/bench seats with saddle-brown headrests visible through the rear
  window, door cards, headliner, interior rearview mirror) — hidden when seated inside.
- `steering_wheel`: animated steering wheel node inside the cab (rotates with steering angle!).
"""

from __future__ import annotations

import math
import bpy

from .surface import (
    BodyMesh,
    cab_tumblehome_x,
    flank_x,
    rear_win_pt,
    roof_half_width,
    roof_y,
    screen_pt,
    side_win_pt,
)

GLASS_REC = "canopy_glass"
SEAL_REC = "rubber:#121417,0.28"
CHROME_REC = "metal_chrome:#cfd5db,0.12"
DASH_TOP = "vinyl_coaming:#24262b,0.38"
DASH_TAN = "plastic_soft:#8e7a64,0.34"
SEAT_REC = "cloth_seat:#383c42,0.42"
LEATHER_REC = "leather:#633c23,0.38"
HEADLINER_REC = "cloth_suit:#a69e8e,0.30"
DOOR_TRIM = "plastic_hard:#2c2f34,0.32"
MIRROR_GLASS = "visor"


def build_cab_glass(lod: str = "full", collection: bpy.types.Collection | None = None) -> bpy.types.Object:
    """Curved windscreen, side windows, and sliding rear window (`canopy_glass`)."""
    bm = BodyMesh("cab_glass", lod=lod, collection=collection)
    nu = 14 if lod == "full" else (10 if lod == "tv" else 6)
    nt = 8 if lod == "full" else 5

    # 1. Curved windscreen
    ws = [[screen_pt(-1.0 + 2.0 * iu / nu, it / nt) for it in range(nt + 1)] for iu in range(nu + 1)]
    bm.grid(ws, GLASS_REC, smooth=True, out_dir_car=(0.0, 0.55, 0.85))

    # 2. Front and rear side windows (left and right)
    for h in (-1.0, 1.0):
        for front in (True, False):
            nu_s = 6 if lod == "full" else 4
            sw = [[side_win_pt(h, front, iu / nu_s, it / nt) for it in range(nt + 1)] for iu in range(nu_s + 1)]
            bm.grid(sw, GLASS_REC, smooth=True, out_dir_car=(h, 0.25, 0.0))

    # 3. Sliding rear window (3 panes: fixed left, slightly inset center slider, fixed right!)
    nu_r = 12 if lod == "full" else 8
    nt_r = 6 if lod == "full" else 4
    for u0, u1, dz in ((-1.0, -0.32, 0.0), (-0.33, 0.33, 0.014), (0.32, 1.0, 0.0)):
        seg_u = max(3, nu_r // 3)
        rw = []
        for iu in range(seg_u + 1):
            u = u0 + (u1 - u0) * iu / seg_u
            row = []
            for it in range(nt_r + 1):
                x, y, z = rear_win_pt(u, it / nt_r)
                row.append((x, y, z + dz))
            rw.append(row)
        bm.grid(rw, GLASS_REC, smooth=True, out_dir_car=(0.0, 0.12, -1.0))

    return bm.finish(glb_node="cab_glass", weighted_normals=False)


def build_window_seals(lod: str = "full", collection: bpy.types.Collection | None = None) -> bpy.types.Object:
    """Thick EPDM rubber perimeter weatherstrips around every window + sliding rear window tracks & latch."""
    bm = BodyMesh("cab_seals", lod=lod, collection=collection)
    sides = 8 if lod == "full" else 6

    # 1. Windscreen perimeter rubber seal
    top_e = [screen_pt(-1.0 + 2.0 * i / 12.0, 1.0) for i in range(13)]
    bot_e = [screen_pt(-1.0 + 2.0 * i / 12.0, 0.0) for i in range(13)]
    bm.tube(top_e, 0.016, SEAL_REC, sides=sides)
    bm.tube(bot_e, 0.016, SEAL_REC, sides=sides)
    for h in (-1.0, 1.0):
        side_e = [screen_pt(h, i / 8.0) for i in range(9)]
        bm.tube(side_e, 0.015, SEAL_REC, sides=sides)

    # 2. Side window weatherstrips + lower beltline wipe seal + slim bright sill accent
    for h in (-1.0, 1.0):
        for front in (True, False):
            # Bottom, top, front, rear edges
            bm.tube([side_win_pt(h, front, i / 6.0, 0.0) for i in range(7)], 0.015, SEAL_REC, sides=sides)
            bm.tube([side_win_pt(h, front, i / 6.0, 1.0) for i in range(7)], 0.014, SEAL_REC, sides=sides)
            bm.tube([side_win_pt(h, front, 0.0, i / 6.0) for i in range(7)], 0.013, SEAL_REC, sides=sides)
            bm.tube([side_win_pt(h, front, 1.0, i / 6.0) for i in range(7)], 0.013, SEAL_REC, sides=sides)
        # Continuous slim chrome beltline trim bead below both side windows
        belt = []
        for i in range(11):
            z = -0.695 + 1.675 * i / 10.0
            x = h * (flank_x(1.142, z, with_flare=False) + 0.004)
            belt.append((x, 1.140, z))
        bm.tube(belt, 0.0055, CHROME_REC, sides=6)

    # 3. Sliding rear window perimeter rubber seal + vertical slider rails + center latch!
    bm.tube([rear_win_pt(-1.0 + 2.0 * i / 12.0, 0.0) for i in range(13)], 0.018, SEAL_REC, sides=sides)
    bm.tube([rear_win_pt(-1.0 + 2.0 * i / 12.0, 1.0) for i in range(13)], 0.018, SEAL_REC, sides=sides)
    for u_edge in (-1.0, 1.0):
        bm.tube([rear_win_pt(u_edge, i / 6.0) for i in range(7)], 0.018, SEAL_REC, sides=sides)
    # Two vertical tracks framing the sliding center pane (at u = +/-0.325)
    for u_tr in (-0.325, 0.325):
        track = []
        for i in range(7):
            x, y, z = rear_win_pt(u_tr, i / 6.0)
            track.append((x, y, z + 0.006))
        bm.tube(track, 0.012, SEAL_REC, sides=6)
    # Upper and lower horizontal slider guide channels
    for t_ch in (0.04, 0.96):
        ch = []
        for i in range(9):
            x, y, z = rear_win_pt(-0.96 + 1.92 * i / 8.0, t_ch)
            ch.append((x, y, z + 0.008))
        bm.tube(ch, 0.009, SEAL_REC, sides=6)
    # Interior sliding-window latch handle visible through the glass
    lx, ly, lz = rear_win_pt(0.28, 0.45)
    bm.rounded_box((lx - 0.016, ly, lz + 0.020), (0.042, 0.072, 0.024), SEAL_REC, bevel=0.004, segs=1)
    bm.rounded_box((lx - 0.022, ly, lz + 0.024), (0.016, 0.042, 0.012), CHROME_REC, bevel=0.002, segs=1)

    return bm.finish(glb_node="cab_seals")


def build_cab_interior(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Exterior-visible cabin interior matching `pickup_cab`'s two-tone charcoal/tan/saddle palette.
    Placed on node `cab_interior` (hidden when camera is seated inside the truck so `pickup_cab.glb` takes over)
    plus animated `steering_wheel` node.
    """
    bm = BodyMesh("cab_interior", lod=lod, collection=collection)

    # 1. Two-tone curved dashboard (dark charcoal upper crash pad + warm saddle-tan lower fascia)
    bm.rounded_box((0.0, 1.075, 0.77), (1.72, 0.115, 0.44), DASH_TOP, bevel=0.028, segs=2)
    bm.rounded_box((0.0, 0.915, 0.74), (1.70, 0.24, 0.36), DASH_TAN, bevel=0.020, segs=2)
    # Instrument cluster binnacle hood above driver side (-X = -0.40)
    bm.rounded_box((-0.40, 1.155, 0.67), (0.44, 0.11, 0.26), DASH_TOP, bevel=0.024, segs=2)
    # Steering column shroud
    bm.tube([(-0.40, 0.97, 0.64), (-0.40, 1.105, 0.37)], [0.048, 0.036], DOOR_TRIM, sides=10)
    # Center floor console & manual gearstick silhouette
    bm.rounded_box((0.0, 0.68, 0.22), (0.30, 0.24, 0.85), DOOR_TRIM, bevel=0.018, segs=2)
    bm.tube([(-0.045, 0.72, 0.30), (-0.045, 1.02, 0.24)], [0.010, 0.008], CHROME_REC, sides=8)
    bm.rounded_box((-0.045, 1.04, 0.24), (0.044, 0.052, 0.044), SEAL_REC, bevel=0.014, segs=2)

    # 2. Driver & passenger seats with sculpted bolsters and saddle-brown leather headrests
    #    (these headrests are prominently visible through the rear sliding window!)
    for sx in (-0.40, 0.40):
        # Seat cushion
        bm.rounded_box((sx, 0.71, -0.27), (0.50, 0.17, 0.48), SEAT_REC, bevel=0.045, segs=2)
        # Reclined sculpted backrest
        bm.rounded_box((sx, 1.04, -0.57), (0.48, 0.56, 0.14), SEAT_REC, bevel=0.042, segs=2, rot_euler_car=(-0.18, 0.0, 0.0))
        # Twin chrome headrest posts
        for px in (-0.075, 0.075):
            bm.tube([(sx + px, 1.29, -0.60), (sx + px, 1.37, -0.61)], 0.007, CHROME_REC, sides=6)
        # Contoured saddle-leather head restraint
        bm.rounded_box((sx, 1.445, -0.615), (0.255, 0.185, 0.115), LEATHER_REC, bevel=0.036, segs=2, rot_euler_car=(-0.10, 0.0, 0.0))

    # 3. Interior door cards, parchment headliner, sun visors, and interior rearview mirror
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.85, 0.84, 0.12), (0.07, 0.58, 1.62), DOOR_TRIM, bevel=0.015, segs=1)
        # Sun visors tucked under front roof header
        bm.rounded_box((h * 0.36, 1.72, 0.32), (0.36, 0.022, 0.15), HEADLINER_REC, bevel=0.008, segs=1)
    # Parchment roof headliner (closes cab interior top cleanly)
    bm.rounded_box((0.0, 1.805, -0.14), (1.36, 0.030, 0.98), HEADLINER_REC, bevel=0.008, segs=1)
    # Interior cab rear wall panel & dark floor carpet
    bm.rounded_box((0.0, 0.86, -0.71), (1.68, 0.62, 0.04), DOOR_TRIM, bevel=0.006, segs=1)
    bm.rounded_box((0.0, 0.56, 0.08), (1.68, 0.04, 1.56), SEAL_REC, bevel=0.004, segs=1)
    # Interior rearview mirror hanging from windscreen header
    bm.tube([(-0.02, 1.76, 0.38), (-0.02, 1.63, 0.45)], 0.008, SEAL_REC, sides=6)
    bm.rounded_box((-0.02, 1.61, 0.45), (0.215, 0.056, 0.024), SEAL_REC, bevel=0.008, segs=2)

    interior_obj = bm.finish(glb_node="cab_interior")

    # 4. Separate animated steering wheel node at exact hub (-0.40, 1.122, 0.34), tilted 24 deg
    hub = (-0.40, 1.122, 0.34)
    tilt = math.radians(24.0)
    sw = BodyMesh("steering_wheel", lod=lod, collection=collection)
    ct, st = math.cos(tilt), math.sin(tilt)
    # Rim torus in tilted wheel plane
    n_rim = 24 if lod == "full" else 16
    r_wheel = 0.190
    rim_path = []
    for k in range(n_rim + 1):
        a = 2.0 * math.pi * k / n_rim
        lx = r_wheel * math.cos(a)
        ly = r_wheel * math.sin(a)
        rim_path.append((hub[0] + lx, hub[1] + ly * ct, hub[2] - ly * st))
    sw.tube(rim_path, 0.017, SEAL_REC, sides=8, cap0=False, cap1=False, smooth=True)
    # 3 spokes & center horn pad
    for ang_deg in (200.0, 340.0, 270.0):
        a = math.radians(ang_deg)
        lx, ly = r_wheel * 0.92 * math.cos(a), r_wheel * 0.92 * math.sin(a)
        sw.tube([hub, (hub[0] + lx, hub[1] + ly * ct, hub[2] - ly * st)], [0.016, 0.012], DOOR_TRIM, sides=6)
    sw.rounded_box(hub, (0.125, 0.105, 0.048), DOOR_TRIM, bevel=0.016, segs=2, rot_euler_car=(tilt, 0.0, 0.0))
    sw_obj = sw.finish(glb_node="steering_wheel", origin_car=hub)

    return [interior_obj, sw_obj]
