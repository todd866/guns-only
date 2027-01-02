"""Front nose (grille, multi-element headlamps, bumper) and rear assembly (sculpted tail lamps,
step bumper, license plate + lamps, tow hitch & electrical sockets, CHMSL, roof marker lamps, mud flaps).

No real maker's grille, badge, or lamp shape: original Kodiak Alaska work-truck design.
"""

from __future__ import annotations

import math
import bpy

from .surface import (
    BodyMesh,
    flank_x,
    nose_plan_z,
    roof_y,
    smoothstep,
    tail_plan_z,
)

SKIN_REC = "skin"
CHROME_REC = "metal_chrome:#dfe5eb,0.06"
SATIN_REC = "metal_bare:#b4bcc4,0.16"
TRIM_BLK = "plastic_hard:#16191e,0.14"
RUBBER_REC = "rubber:#111316,0.14"
DARK_MESH = "metal_anodised:#14161a,0.22"
RECOVERY_RED = "paint_gloss:#c42614,0.16"
PLATE_REC = "decal:#e5a91a,0.14"

# Live-lit lamp materials (mapped directly by car.wgsl via MATERIALS constants!)
LIGHT_RED = "light_red"      # tail / brake / CHMSL
LIGHT_WHITE = "light_white"  # headlamps / reverse / plate lamps / cargo lamps
LIGHT_AMBER = "light_green"  # amber turn signals, side markers, roof clearance lamps
LENS_GLASS = "hud_glass"     # crystal-clear polycarbonate outer covers over lamp reflectors


def _build_front_nose(bm: BodyMesh, bm_lens: BodyMesh, lod: str) -> None:
    """Original Kodiak tall upright working-truck grille (~50 cm tall, >65% of front height),
    high multi-element headlamps beside the grille right under the level hood brow,
    and raised high-clearance chrome/graphite front bumper (~0.45 m daylight underneath).
    """
    # ---- 1. Raised working-truck chrome front bumper (y = 0.450..0.640 m) ----
    nx = 16 if lod == "full" else 10
    bump_prof = [
        (0.450, -0.040),  # lower steel edge (0.45 m clearance!)
        (0.482,  0.036),  # lower steel roll
        (0.515,  0.068),  # front bumper peak
        (0.605,  0.072),  # upper front face
        (0.635,  0.052),  # upper bevel roll
        (0.652, -0.008),  # top trim pad
        (0.654, -0.140),  # return to nose
    ]
    b_rings = []
    for i in range(nx + 1):
        u = -1.0 + 2.0 * i / nx
        x = u * 0.980
        zp = nose_plan_z(x)
        wrap_drop = 0.012 * max(0.0, abs(u) - 0.85) / 0.15
        wrap_back = 0.108 * (max(0.0, abs(u) - 0.82) / 0.18) ** 1.65
        ring = [(x, y + wrap_drop, zp + dz - wrap_back) for y, dz in bump_prof]
        b_rings.append(ring)
    bm.loft_rings(b_rings, CHROME_REC, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Slim tucked dark air dam valance recessed cleanly underneath (0.415..0.458 m)
    val_rings = []
    for i in range(13):
        u = -1.0 + 2.0 * i / 12.0
        x = u * 0.90
        zp = nose_plan_z(x)
        val_rings.append([
            (x, 0.415, zp - 0.048),
            (x, 0.458, zp - 0.008),
            (x, 0.460, zp - 0.105),
            (x, 0.415, zp - 0.115),
        ])
    bm.loft_rings(val_rings, RUBBER_REC, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Upper matte-black bumper cap pad
    top_rings = []
    for i in range(13):
        u = -1.0 + 2.0 * i / 12.0
        x = u * 0.960
        zp = nose_plan_z(x)
        top_rings.append([
            (x, 0.632, zp + 0.056),
            (x, 0.660, zp + 0.020),
            (x, 0.662, zp - 0.095),
            (x, 0.636, zp - 0.095),
        ])
    bm.loft_rings(top_rings, TRIM_BLK, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Center lower air intake pocket + front license plate bracket (center y = 0.545 m)
    bm.rounded_box((0.0, 0.545, nose_plan_z(0.0) + 0.068), (0.58, 0.112, 0.036), DARK_MESH, bevel=0.008, segs=1)
    bm.rounded_box((0.0, 0.545, nose_plan_z(0.0) + 0.084), (0.315, 0.155, 0.016), PLATE_REC, bevel=0.004, segs=1)

    # Front fog lamps & twin forged tow hooks
    for h in (-1.0, 1.0):
        xf = h * 0.64
        zf = nose_plan_z(xf) + 0.058
        bm.rounded_box((xf, 0.548, zf - 0.010), (0.152, 0.092, 0.032), TRIM_BLK, bevel=0.010, segs=2)
        bm.tube([(xf, 0.548, zf - 0.002), (xf, 0.548, zf + 0.014)], [0.038, 0.030], LIGHT_WHITE, sides=12)
        bm_lens.tube([(xf, 0.548, zf + 0.015), (xf, 0.548, zf + 0.022)], [0.042, 0.038], LENS_GLASS, sides=12)
        # Forged front recovery tow hooks peeking out of lower bumper slots
        xh = h * 0.41
        zh = nose_plan_z(xh)
        bm.tube(
            [(xh, 0.460, zh - 0.08), (xh, 0.452, zh + 0.035), (xh + h * 0.035, 0.452, zh + 0.048), (xh + h * 0.055, 0.460, zh - 0.03)],
            0.015, RECOVERY_RED, sides=8,
        )

    # ---- 2. Tall upright Kodiak grille (y = 0.660..1.150 m, 49 cm tall — tucked cleanly under hood brow!) ----
    grille_pts = [
        (-0.485, 0.662), (0.485, 0.662),
        (0.555, 0.725), (0.568, 1.090),
        (0.510, 1.150), (-0.510, 1.150),
        (-0.568, 1.090), (-0.555, 0.725),
    ]
    g_back, g_out, g_front, g_in, g_deep = [], [], [], [], []
    cy_g = 0.910
    for x, y in grille_pts:
        zp = nose_plan_z(x)
        # Nearly upright front (only ~12 mm gentle rake over 500 mm height!)
        rake = -0.012 * ((y - 0.662) / 0.496)
        g_back.append((x * 1.02, cy_g + (y - cy_g) * 1.02, zp + rake - 0.064))
        g_out.append((x * 1.01, cy_g + (y - cy_g) * 1.01, zp + rake + 0.008))
        g_front.append((x * 0.98, cy_g + (y - cy_g) * 0.98, zp + rake + 0.026))
        g_in.append((x * 0.91, cy_g + (y - cy_g) * 0.91, zp + rake + 0.018))
        g_deep.append((x * 0.90, cy_g + (y - cy_g) * 0.89, zp + rake - 0.048))
    bm.loft_rings([g_back, g_out, g_front, g_in, g_deep], CHROME_REC, closed_ring=True, cap0=False, cap1=False, smooth=True)

    # Deep dark radiator & mesh backing plate behind tall grille
    mesh_pts = []
    for iy in range(4):
        y = 0.680 + 0.460 * iy / 3.0
        rake = -0.012 * ((y - 0.662) / 0.496)
        row = []
        for ix in range(9):
            x = -0.52 + 1.04 * ix / 8.0
            row.append((x, y, nose_plan_z(x) + rake - 0.044))
        mesh_pts.append(row)
    bm.grid(mesh_pts, DARK_MESH, smooth=False, out_dir_car=(0.0, 0.0, 1.0))

    # Horizontal recessed louver slats + two bold satin-chrome structural twin bars across the tall grille!
    for row_i in range(8):
        y = 0.712 + 0.056 * row_i
        is_bold = row_i in (2, 5)
        bar_h = 0.028 if is_bold else 0.011
        bar_d = 0.010 if is_bold else -0.020
        rec = SATIN_REC if is_bold else TRIM_BLK
        rake = -0.012 * ((y - 0.662) / 0.496)
        b_list = []
        for ix in range(9):
            x = -0.515 + 1.030 * ix / 8.0
            zp = nose_plan_z(x) + rake + bar_d
            b_list.append([
                (x, y - bar_h * 0.5, zp - 0.024),
                (x, y - bar_h * 0.5, zp + 0.008),
                (x, y + bar_h * 0.5, zp + 0.008),
                (x, y + bar_h * 0.5, zp - 0.024),
            ])
        bm.loft_rings(b_list, rec, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Vertical structural sub-bars behind horizontal slats for authentic heavy-duty truck grille depth
    for xv in (-0.30, 0.0, 0.30):
        zp = nose_plan_z(xv) - 0.024
        bm.rounded_box((xv, 0.910, zp), (0.018, 0.435, 0.022), DARK_MESH, bevel=0.003, segs=1)

    # Original geometric Kodiak mountain-diamond emblem centered high on the tall grille (y = 0.910 m)
    em_z = nose_plan_z(0.0) + 0.018
    em_ring0 = [(0.0, 0.855, em_z - 0.012), (0.105, 0.910, em_z - 0.012), (0.0, 0.965, em_z - 0.012), (-0.105, 0.910, em_z - 0.012)]
    em_ring1 = [(0.0, 0.864, em_z + 0.008), (0.094, 0.910, em_z + 0.008), (0.0, 0.956, em_z + 0.008), (-0.094, 0.910, em_z + 0.008)]
    bm.loft_rings([em_ring0, em_ring1], CHROME_REC, closed_ring=True, cap0=False, cap1=True, smooth=False)
    bm.rounded_box((0.0, 0.910, em_z + 0.006), (0.102, 0.050, 0.006), TRIM_BLK, bevel=0.002, segs=1)

    # ---- 3. High multi-element wrap-around headlamps (y = 0.785..1.138 m, right beside tall grille!) ----
    for h in (-1.0, 1.0):
        # Painted front fascia cheek bridge below the high headlamp (meets f_wrap cleanly at x = 0.920!)
        fas_pts = []
        for iy in range(4):
            y = 0.652 + (0.788 - 0.652) * iy / 3.0
            row = []
            for ix in range(5):
                x = h * (0.515 + (0.920 - 0.515) * ix / 4.0)
                row.append((x, y, nose_plan_z(x) - 0.010))
            fas_pts.append(row)
        bm.grid(fas_pts, SKIN_REC, smooth=True, out_dir_car=(h * 0.2, 0.0, 1.0))

        # Deep dark headlamp housing bucket recessed behind the clear lens (y = 0.785..1.138 m)
        bk_pts = []
        for iy in range(5):
            y = 0.785 + (1.135 - 0.785) * iy / 4.0
            row = []
            for ix in range(6):
                x = h * (0.572 + (0.930 - 0.572) * ix / 5.0)
                row.append((x, y, nose_plan_z(x) - 0.078))
            bk_pts.append(row)
        bm.grid(bk_pts, TRIM_BLK, smooth=True, out_dir_car=(h * 0.25, 0.0, 1.0))

        # Sculpted twin high-mounted chrome reflector bowls (main low/high beam + inner high beam)
        for cx_off, cy_b, rad in ((0.675, 0.992, 0.082), (0.828, 0.996, 0.074)):
            cx_l = h * cx_off
            zc = nose_plan_z(cx_l) - 0.006
            bowl_prof = [
                (0.012, -0.064),
                (rad * 0.48, -0.054),
                (rad * 0.82, -0.025),
                (rad, -0.004),
                (rad + 0.010, -0.006),
            ]
            bm.revolved(bowl_prof, (cx_l, cy_b, zc), (0.0, 0.0, 1.0), CHROME_REC, sides=16 if lod == "full" else 12)
            bm.revolved(
                [(0.001, -0.012), (rad * 0.46, -0.014), (rad * 0.52, -0.032)],
                (cx_l, cy_b, zc), (0.0, 0.0, 1.0), LIGHT_WHITE, sides=14 if lod == "full" else 10,
            )

        # Lower/outboard amber turn-signal & side-marker reflector bar below the main beams!
        xa = h * 0.780
        za = nose_plan_z(xa) - 0.022
        bm.rounded_box((xa, 0.842, za), (0.245, 0.072, 0.044), LIGHT_AMBER, bevel=0.010, segs=2, rot_euler_car=(0.0, -h * 0.14, 0.0))
        # Crisp upper DRL accent bar tucked just under the hood brow
        bm.rounded_box((h * 0.745, 1.106, nose_plan_z(h * 0.745) - 0.018), (0.30, 0.018, 0.018), LIGHT_WHITE, bevel=0.004, segs=1)

        # Curved crystal-clear outer polycarbonate headlamp cover (`hud_glass`) flush with fender & tall grille!
        lens_pts = []
        for iy in range(6):
            y = 0.782 + (1.138 - 0.782) * iy / 5.0
            rake = -0.010 * ((y - 0.782) / 0.356)
            row = []
            for ix in range(8):
                t = ix / 7.0
                x = h * (0.568 + (0.945 - 0.568) * t)
                z = nose_plan_z(x) + rake + 0.010 - 0.012 * ((y - 0.96) / 0.18) ** 2 - 0.024 * (t ** 3)
                if t > 0.82:
                    x = h * flank_x(y, z, with_flare=False)
                row.append((x, y, z))
            lens_pts.append(row)
        bm_lens.grid(lens_pts, LENS_GLASS, smooth=True, out_dir_car=(h * 0.35, 0.05, 1.0))


def _build_rear_lamps_and_bumper(bm: BodyMesh, bm_lens: BodyMesh, lod: str) -> None:
    """Wrap-around multi-chamber tail lamps with clear covers, raised chrome step bumper (~0.45 m clearance),
    Alaska license plate + twin number-plate lamps, hitch receiver + trailer electrical sockets,
    mud flaps, CHMSL, and roof marker lamps.
    """
    # ---- 1. Sculpted wrap-around tail lamps (left & right, y = 0.672..1.156 m) ----
    for h in (-1.0, 1.0):
        z_t = tail_plan_z(0.89)
        bm.rounded_box((h * 0.902, 0.914, z_t + 0.068), (0.168, 0.486, 0.085), RUBBER_REC, bevel=0.016, segs=2)

        # Slim black rubber outer gasket perimeter bezel tucked cleanly FLUSH inside flank_x
        bm.rounded_box((h * 0.834, 0.914, z_t + 0.006), (0.014, 0.476, 0.034), RUBBER_REC, bevel=0.004, segs=1)
        bm.rounded_box((h * 0.896, 1.150, z_t + 0.022), (0.128, 0.014, 0.046), RUBBER_REC, bevel=0.004, segs=1)
        bm.rounded_box((h * 0.896, 0.678, z_t + 0.022), (0.128, 0.014, 0.046), RUBBER_REC, bevel=0.004, segs=1)

        # Deep sculpted optical reflector chambers behind the clear lens:
        #   Upper ruby-red brake/tail pod: y = 0.906..1.142 (center 1.024)
        #   Middle white reverse bowl:     y = 0.822..0.896 (center 0.859)
        #   Lower ruby-red tail/brake pod: y = 0.684..0.812 (center 0.748)
        z_ref = z_t + 0.008
        bm.rounded_box((h * 0.905, 1.024, z_ref), (0.136, 0.236, 0.044), LIGHT_RED, bevel=0.014, segs=2)
        bm.rounded_box((h * 0.902, 0.859, z_ref), (0.130, 0.074, 0.042), LIGHT_WHITE, bevel=0.011, segs=2)
        bm.rounded_box((h * 0.905, 0.748, z_ref), (0.132, 0.126, 0.044), LIGHT_RED, bevel=0.012, segs=2)
        bm.rounded_box((h * 0.962, 0.895, z_ref + 0.056), (0.042, 0.265, 0.088), LIGHT_AMBER, bevel=0.010, segs=2)
        for y_div in (0.901, 0.817):
            bm.rounded_box((h * 0.904, y_div, z_ref - 0.010), (0.134, 0.010, 0.028), CHROME_REC, bevel=0.003, segs=1)

        # Curved crystal-clear polycarbonate outer tail lamp cover (`hud_glass`) wrapping smoothly onto flank!
        n_ang = 9 if lod == "full" else 6
        ny_l = 7 if lod == "full" else 5
        tl_pts = []
        for iy in range(ny_l + 1):
            ty = iy / ny_l
            y = 0.676 + (1.154 - 0.676) * ty
            bow_y = 1.0 - (2.0 * ty - 1.0) ** 2
            end_tuck = 1.0 - smoothstep(0.0, 0.14, ty) * (1.0 - smoothstep(0.86, 1.0, ty))
            row = []
            for ia in range(n_ang + 1):
                ta = ia / n_ang
                if ta <= 0.55:
                    u = ta / 0.55
                    x_fl = flank_x(y, -3.058, with_flare=False) - 0.006 * end_tuck
                    x = h * (0.834 + (x_fl - 0.834) * u)
                    z = tail_plan_z(0.88) - 0.024 * (0.60 + 0.40 * bow_y) + 0.012 * end_tuck + 0.022 * (u * u)
                else:
                    u = (ta - 0.55) / 0.45
                    z = (tail_plan_z(0.95) - 0.008 + 0.010 * end_tuck) + 0.132 * u
                    x = h * (flank_x(y, z, with_flare=False) + 0.004 * (1.0 - u))
                row.append((x, y, z))
            tl_pts.append(row)
        bm_lens.grid(tl_pts, LENS_GLASS, smooth=True, out_dir_car=(h * 0.5, 0.05, -0.9))

    # ---- 2. Raised chrome/satin wrap-around rear step bumper (y = 0.445..0.638 m) ----
    nx_b = 20 if lod == "full" else 12
    rb_rings = []
    for i in range(nx_b + 1):
        u = -1.0 + 2.0 * i / nx_b
        x = u * 0.992
        ax = abs(x)
        wrap_z = 0.145 * (max(0.0, ax - 0.84) / 0.155) ** 1.7
        plate_in = 0.058 * (1.0 - smoothstep(0.175, 0.235, ax))
        step_dip = 0.048 * smoothstep(0.64, 0.71, ax) * (1.0 - smoothstep(0.86, 0.93, ax))
        z_face = -3.162 + wrap_z + plate_in
        ring = [
            (x, 0.442, z_face + 0.125),              # underside back (~0.45 m clearance!)
            (x, 0.448, z_face + 0.022),              # lower bevel
            (x, 0.486, z_face - 0.004),              # lower chrome face
            (x, 0.598 - step_dip, z_face - 0.006),   # upper chrome face (dips for corner step!)
            (x, 0.630 - step_dip, z_face + 0.014),   # top rolled edge
            (x, 0.636 - step_dip * 0.4, z_face + 0.135),  # top step deck back
        ]
        rb_rings.append(ring)
    bm.loft_rings(rb_rings, CHROME_REC, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Molded dark non-slip ribbed rubber top step pads (left, center drop step, right)
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.62, 0.638, -3.098), (0.68, 0.022, 0.132), RUBBER_REC, bevel=0.006, segs=2)
        bm.rounded_box((h * 0.78, 0.568, -3.120), (0.19, 0.024, 0.095), RUBBER_REC, bevel=0.005, segs=1)
    bm.rounded_box((0.0, 0.464, -3.095), (0.46, 0.018, 0.095), RUBBER_REC, bevel=0.005, segs=1)

    # ---- 3. License plate pocket, golden Alaska plate ('AK 907'), and twin number plate lamps ----
    bm.rounded_box((0.0, 0.545, -3.112), (0.355, 0.175, 0.016), TRIM_BLK, bevel=0.004, segs=1)
    bm.rounded_box((0.0, 0.545, -3.122), (0.318, 0.156, 0.008), PLATE_REC, bevel=0.002, segs=1)
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.195, 0.592, -3.128), (0.046, 0.028, 0.024), TRIM_BLK, bevel=0.005, segs=1)
        bm.rounded_box((h * 0.184, 0.582, -3.138), (0.026, 0.016, 0.014), LIGHT_WHITE, bevel=0.002, segs=1)

    # ---- 4. Class IV Tow Hitch Receiver, Safety Chain Loops, Recovery Shackles & Trailer Electrical Sockets ----
    bm.tube([(-0.62, 0.402, -3.02), (0.62, 0.402, -3.02)], 0.034, TRIM_BLK, sides=8)
    bm.rounded_box((0.0, 0.395, -3.115), (0.088, 0.088, 0.210), TRIM_BLK, bevel=0.006, segs=1)
    bm.rounded_box((0.0, 0.395, -3.210), (0.104, 0.104, 0.024), TRIM_BLK, bevel=0.004, segs=1)
    bm.rounded_box((0.0, 0.395, -3.220), (0.056, 0.056, 0.010), RUBBER_REC, bevel=0.002, segs=1)
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.092, 0.386, -3.155), (0.056, 0.016, 0.072), TRIM_BLK, bevel=0.003, segs=1)
    bm.rounded_box((-0.265, 0.510, -3.148), (0.098, 0.058, 0.028), TRIM_BLK, bevel=0.006, segs=1)
    bm.tube([(-0.285, 0.510, -3.152), (-0.285, 0.510, -3.172)], [0.020, 0.019], RUBBER_REC, sides=12)
    bm.rounded_box((-0.238, 0.510, -3.164), (0.024, 0.014, 0.018), RUBBER_REC, bevel=0.002, segs=1)
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.565, 0.415, -3.128), (0.076, 0.088, 0.058), RECOVERY_RED, bevel=0.014, segs=2)
        bm.rounded_box((h * 0.565, 0.415, -3.136), (0.038, 0.044, 0.050), RUBBER_REC, bevel=0.004, segs=1)

    # ---- 5. Sculpted ribbed rubber mud flaps behind rear (and small front) wheels ----
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.822, 0.365, -2.570), (0.340, 0.275, 0.016), RUBBER_REC, bevel=0.005, segs=1)
        bm.rounded_box((h * 0.822, 0.288, -2.581), (0.230, 0.022, 0.008), SATIN_REC, bevel=0.002, segs=1)
        bm.rounded_box((h * 0.855, 0.405, 1.062), (0.255, 0.175, 0.014), RUBBER_REC, bevel=0.004, segs=1)

    # ---- 6. Third brake lamp (CHMSL) + white cargo lamps centered at top rear of cab ----
    yc_h = roof_y(0.0, -0.660) - 0.018
    zc_h = -0.666
    bm.rounded_box((0.0, yc_h, zc_h + 0.004), (0.365, 0.056, 0.042), TRIM_BLK, bevel=0.012, segs=2)
    bm.rounded_box((0.0, yc_h, zc_h - 0.020), (0.198, 0.032, 0.018), LIGHT_RED, bevel=0.005, segs=1)
    for h in (-1.0, 1.0):
        bm.rounded_box((h * 0.134, yc_h, zc_h - 0.018), (0.058, 0.030, 0.016), LIGHT_WHITE, bevel=0.004, segs=1)
    bm_lens.rounded_box((0.0, yc_h, zc_h - 0.031), (0.332, 0.038, 0.008), LENS_GLASS, bevel=0.003, segs=1)

    # ---- 7. Five amber cab roof marker / clearance lamps across front roof brow ----
    for xm in (-0.54, -0.145, 0.0, 0.145, 0.54):
        zm = 0.255 + 0.028 * (1.0 - (xm / 0.65) ** 2)
        ym = roof_y(xm, zm) + 0.012
        bm.rounded_box((xm, ym, zm), (0.068, 0.022, 0.092), TRIM_BLK, bevel=0.008, segs=2)
        bm.rounded_box((xm, ym + 0.008, zm + 0.010), (0.054, 0.018, 0.064), LIGHT_AMBER, bevel=0.007, segs=2)
        bm_lens.rounded_box((xm, ym + 0.010, zm + 0.012), (0.058, 0.020, 0.068), LENS_GLASS, bevel=0.007, segs=1)


def build_front_and_rear(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Return `[solid_front_rear_obj, lamp_lenses_obj]`."""
    bm = BodyMesh("front_rear", lod=lod, collection=collection)
    bm_lens = BodyMesh("lamp_lenses", lod=lod, collection=collection)
    _build_front_nose(bm, bm_lens, lod)
    _build_rear_lamps_and_bumper(bm, bm_lens, lod)
    return [bm.finish(glb_node="front_rear"), bm_lens.finish(glb_node="lamp_lenses", weighted_normals=False)]
