"""Exterior trim accessories (towing mirrors with amber turn lamps, animated windscreen wipers,
whip antenna) and full underbody chassis/running gear (ladder frame, solid rear axle + diff,
leaf springs, rear shocks, driveshaft, fuel tank, exhaust + chrome tailpipe, spare tyre).
"""

from __future__ import annotations

import math
import bpy

from .surface import AXLE_F, AXLE_R, BodyMesh, flank_x, screen_pt

SKIN_REC = "skin"
TRIM_BLK = "plastic_hard:#16191e,0.14"
RUBBER_REC = "rubber:#121417,0.16"
CHROME_REC = "metal_chrome:#dfe5eb,0.06"
FRAME_IRON = "metal_cast:#202328,0.32"
ALUM_EXHAUST = "metal_bare:#9ea4aa,0.28"
SHOCK_BLUE = "paint_satin:#2c5684,0.24"
MIRROR_GLASS = "visor"
LIGHT_AMBER = "light_green"
LENS_GLASS = "hud_glass"
TYRE_REC = "tyre"


def build_mirrors_and_antenna(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Sculpted towing mirrors (twin arms, black body, painted upper cap, flat + convex glass,
    and outboard amber LED turn-signal strip) + right-fender whip antenna.
    """
    bm = BodyMesh("trim_ext", lod=lod, collection=collection)
    bm_lens = BodyMesh("trim_lenses", lod=lod, collection=collection)

    for h in (-1.0, 1.0):
        # Triangular matte-black door sail mount gusset at front lower corner of front window
        bm.rounded_box((h * 0.905, 1.215, 0.855), (0.048, 0.145, 0.165), TRIM_BLK, bevel=0.010, segs=2)

        # Twin sculpted horizontal telescoping support arms
        for y_arm in (1.205, 1.270):
            bm.tube(
                [
                    (h * 0.915, y_arm, 0.845),
                    (h * 1.045, y_arm + 0.012, 0.825),
                    (h * 1.155, y_arm + 0.018, 0.790),
                ],
                0.016, TRIM_BLK, sides=8,
            )

        # Contoured towing mirror head (aerodynamic rounded shell + painted upper skull cap!)
        mx, my, mz = h * 1.185, 1.300, 0.770
        # Rounded-rectangle contour in X-Y plane, swept back slightly on outboard edge
        n_m = 16 if lod == "full" else 10
        hw, hh = 0.095, 0.132

        def m_ring(sx: float, sy: float, dz: float) -> list[tuple[float, float, float]]:
            pts = []
            for i in range(n_m):
                a = 2.0 * math.pi * i / n_m
                ca, sa = math.cos(a), math.sin(a)
                u = math.copysign(abs(ca) ** 0.55, ca) * hw * sx
                v = math.copysign(abs(sa) ** 0.55, sa) * hh * sy
                # Slight outboard sweep-back
                sweep = -0.022 * max(0.0, u * h / hw)
                pts.append((mx + u, my + v, mz + dz + sweep))
            return pts

        # Dark housing bezel -> mid body -> front rounded nose (upper half painted `skin` cap!)
        bm.loft_rings(
            [m_ring(0.92, 0.92, -0.008), m_ring(1.00, 1.00, -0.002), m_ring(1.02, 1.02, 0.036), m_ring(0.86, 0.88, 0.082)],
            TRIM_BLK, closed_ring=True, cap0=False, cap1=True, smooth=True,
        )
        # Body-painted aerodynamic upper skull cap (`skin` material!)
        cap_rings = []
        for iz, (dz, sy_lo, sy_hi, sx) in enumerate((
            (0.022, 0.08, 1.03, 1.03),
            (0.058, 0.12, 0.99, 0.98),
            (0.086, 0.22, 0.85, 0.84),
        )):
            row = []
            for k in range(9):
                a = math.pi * k / 8.0
                ca, sa = math.cos(a), math.sin(a)
                u = ca * hw * sx
                v = (sy_lo + (sy_hi - sy_lo) * sa) * hh
                sweep = -0.022 * max(0.0, u * h / hw)
                row.append((mx + u, my + v, mz + dz + sweep))
            cap_rings.append(row)
        bm.grid(cap_rings, SKIN_REC, smooth=True, out_dir_car=(h * 0.2, 0.5, 0.9))

        # Dual mirror glass facing rearward (`visor` material): main flat pane + lower convex spotter!
        bm.rounded_box((mx, my + 0.028, mz - 0.006), (0.156, 0.160, 0.006), MIRROR_GLASS, bevel=0.002, segs=1, rot_euler_car=(0.0, -h * 0.14, 0.0))
        bm.rounded_box((mx, my - 0.084, mz - 0.004), (0.152, 0.056, 0.006), MIRROR_GLASS, bevel=0.002, segs=1, rot_euler_car=(0.05, -h * 0.16, 0.0))
        # Slim black divider bar between main and convex mirror glass
        bm.rounded_box((mx, my - 0.054, mz - 0.008), (0.160, 0.009, 0.008), RUBBER_REC, bevel=0.001, segs=1, rot_euler_car=(0.0, -h * 0.14, 0.0))

        # Outboard amber LED turn-signal strip wrapping from front to outboard flank of mirror!
        tx = mx + h * (hw + 0.001)
        bm.rounded_box((tx, my - 0.005, mz + 0.036), (0.018, 0.034, 0.068), LIGHT_AMBER, bevel=0.005, segs=1)
        bm_lens.rounded_box((tx + h * 0.005, my - 0.005, mz + 0.038), (0.010, 0.038, 0.072), LENS_GLASS, bevel=0.004, segs=1)

    # ---- Whip radio antenna on right front cowl/fender (+X = +0.865, Z = +1.055) ----
    ax, az = 0.865, 1.055
    ay = 1.135
    bm.tube([(ax, ay - 0.010, az), (ax, ay + 0.022, az)], [0.016, 0.009], RUBBER_REC, sides=10)
    # Tapered black whip mast sweeping gently back at 6 deg
    bm.tube([(ax, ay + 0.018, az), (ax + 0.008, ay + 0.770, az - 0.072)], [0.0045, 0.0022], TRIM_BLK, sides=6)
    bm.rounded_box((ax + 0.008, ay + 0.774, az - 0.073), (0.008, 0.008, 0.008), TRIM_BLK, bevel=0.003, segs=1)

    return [bm.finish(glb_node="trim_ext"), bm_lens.finish(glb_node="trim_lenses", weighted_normals=False)]


def build_wipers(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Two articulated exterior windscreen wipers (`wiper_l`, `wiper_r`) pivoted at their cowl spindles."""
    objs = []
    # Left (driver side) and right (passenger side) spindles along cowl base
    configs = [
        ("wiper_l", -0.440, 1.164, 1.020, -0.78, -0.05),
        ("wiper_r",  0.120, 1.164, 1.045,  0.02,  0.76),
    ]
    for name, px, py, pz, u_start, u_end in configs:
        bm = BodyMesh(name, lod=lod, collection=collection)
        # Spindle hub cap
        bm.tube([(px, py - 0.018, pz), (px, py + 0.022, pz)], [0.015, 0.012], TRIM_BLK, sides=10)
        # Blade rests cleanly along lower windscreen surface (t ~ 0.08..0.11)
        b0 = screen_pt(u_start, 0.088)
        b1 = screen_pt(u_end, 0.112)
        b_mid = ((b0[0] + b1[0]) * 0.5, (b0[1] + b1[1]) * 0.5 + 0.006, (b0[2] + b1[2]) * 0.5 + 0.018)
        # Tapered arm from spindle knuckle to blade center
        bm.tube(
            [(px, py + 0.018, pz), ((px + b_mid[0]) * 0.5, (py + b_mid[1]) * 0.5 + 0.014, (pz + b_mid[2]) * 0.5 + 0.020), b_mid],
            [0.010, 0.008, 0.007], TRIM_BLK, sides=6,
        )
        # Curved rubber squeegee blade + metal spine following windscreen bow!
        spine_pts = []
        rubber_pts = []
        for k in range(7):
            f = k / 6.0
            u = u_start + (u_end - u_start) * f
            t = 0.088 + 0.024 * f
            sx, sy, sz = screen_pt(u, t)
            spine_pts.append((sx, sy + 0.004, sz + 0.016))
            rubber_pts.append((sx, sy + 0.002, sz + 0.007))
        bm.tube(spine_pts, 0.0075, TRIM_BLK, sides=6)
        bm.tube(rubber_pts, 0.0055, RUBBER_REC, sides=6)
        objs.append(bm.finish(glb_node=name, origin_car=(px, py, pz)))
    return objs


def build_underbody(lod: str = "full", collection: bpy.types.Collection | None = None) -> bpy.types.Object:
    """Full truck underbody chassis seen when jumping, climbing, or from low chase angles:
    twin boxed ladder-frame rails & crossmembers, solid rear axle + ribbed differential pumpkin,
    multi-leaf spring packs + shackles + rear monotube shocks, driveshaft with U-joints,
    front diff + lower A-arms + skid plate, HDPE fuel tank with straps, exhaust muffler +
    over-axle pipe + chrome rolled tailpipe exiting behind right rear wheel, and spare tyre!
    """
    bm = BodyMesh("underbody", lod=lod, collection=collection)
    sides = 12 if lod == "full" else 8

    # ---- 1. Twin full-length boxed C-channel steel ladder-frame rails + 5 crossmembers ----
    # Raised cleanly behind the 0.468 m sills so daylight under the sills stays ~0.45 m!
    for h in (-1.0, 1.0):
        # Frame rail rises gently over rear axle (-1.98) and front axle (+1.62)
        rail_path = [
            (h * 0.41, 0.49, -3.02),
            (h * 0.41, 0.51, -2.42),
            (h * 0.41, 0.60, AXLE_R),   # arch over rear axle
            (h * 0.41, 0.50, -1.32),
            (h * 0.41, 0.49,  0.85),
            (h * 0.41, 0.56, AXLE_F),   # arch over front suspension
            (h * 0.41, 0.50,  2.52),
        ]
        bm.tube(rail_path, 0.052, FRAME_IRON, sides=6)

    for z_cm, y_cm in ((-2.85, 0.50), (-1.38, 0.50), (-0.10, 0.49), (1.15, 0.50), (2.35, 0.50)):
        bm.rounded_box((0.0, y_cm, z_cm), (0.82, 0.070, 0.085), FRAME_IRON, bevel=0.008, segs=1)

    # ---- 2. Solid rear axle tube + cast-iron central differential pumpkin + rear shocks ----
    bm.tube([(-0.76, 0.415, AXLE_R), (0.76, 0.415, AXLE_R)], 0.048, FRAME_IRON, sides=sides)
    # Central ribbed differential housing ("pumpkin") clearly visible from behind!
    diff_prof = [
        (0.02, -0.155),
        (0.115, -0.135),
        (0.145, -0.045),
        (0.142,  0.055),
        (0.102,  0.145),
        (0.052,  0.220),
    ]
    bm.revolved(diff_prof, (0.0, 0.415, AXLE_R), (0.0, 0.0, 1.0), FRAME_IRON, sides=sides)
    # Bolted rear differential inspection cover plate
    bm.revolved([(0.001, -0.158), (0.108, -0.152), (0.118, -0.132)], (0.0, 0.415, AXLE_R), (0.0, 0.0, 1.0), ALUM_EXHAUST, sides=10)

    # ---- 3. Twin multi-leaf spring packs + shackles + U-bolts + angled rear shocks ----
    for h in (-1.0, 1.0):
        lx = h * 0.545
        # 3 stacked arched steel leaves spanning z = -2.56 .. -1.40
        for leaf_i in range(3 if lod == "full" else 2):
            span = 0.58 - leaf_i * 0.11
            y_off = -leaf_i * 0.015
            l_pts = []
            for k in range(7):
                u = -1.0 + 2.0 * k / 6.0
                z = AXLE_R + u * span
                # Gentle upward bow toward spring eyes
                y = 0.435 + y_off + 0.090 * (u * u)
                l_pts.append([
                    (lx - 0.032, y - 0.006, z),
                    (lx + 0.032, y - 0.006, z),
                    (lx + 0.032, y + 0.006, z),
                    (lx - 0.032, y + 0.006, z),
                ])
            bm.loft_rings(l_pts, FRAME_IRON, closed_ring=True, cap0=True, cap1=True, smooth=False)
        # Front hanger & rear swinging shackle
        bm.rounded_box((lx, 0.510, AXLE_R + 0.58), (0.068, 0.11, 0.052), FRAME_IRON, bevel=0.006, segs=1)
        bm.rounded_box((lx, 0.510, AXLE_R - 0.58), (0.068, 0.11, 0.052), FRAME_IRON, bevel=0.006, segs=1)
        # Angled blue-bodied monotube rear shock absorber
        bm.tube([(h * 0.46, 0.39, AXLE_R + 0.06), (h * 0.40, 0.65, AXLE_R + 0.24)], 0.028, SHOCK_BLUE, sides=8)
        bm.tube([(h * 0.40, 0.63, AXLE_R + 0.22), (h * 0.38, 0.69, AXLE_R + 0.27)], 0.014, CHROME_REC, sides=8)

    # ---- 4. Driveshaft + transfer case / transmission bellhousing ----
    bm.tube([(0.0, 0.51, 0.35), (0.0, 0.425, AXLE_R + 0.22)], 0.044, ALUM_EXHAUST, sides=sides)
    bm.rounded_box((0.0, 0.53, 0.65), (0.34, 0.26, 0.72), ALUM_EXHAUST, bevel=0.040, segs=2)

    # ---- 5. Front suspension (front diff, lower A-arms, tie rods, front skid plate) ----
    bm.rounded_box((0.0, 0.44, AXLE_F), (0.32, 0.22, 0.26), FRAME_IRON, bevel=0.035, segs=2)
    for h in (-1.0, 1.0):
        # Lower control arm & front half-shaft
        bm.tube([(h * 0.24, 0.42, AXLE_F - 0.14), (h * 0.72, 0.40, AXLE_F)], 0.026, FRAME_IRON, sides=6)
        bm.tube([(h * 0.24, 0.42, AXLE_F + 0.14), (h * 0.72, 0.40, AXLE_F)], 0.026, FRAME_IRON, sides=6)
        bm.tube([(h * 0.18, 0.44, AXLE_F), (h * 0.74, 0.42, AXLE_F)], 0.020, RUBBER_REC, sides=8)
    # Brushed steel front off-road skid plate sweeping up to front bumper (high approach clearance!)
    bm.rounded_box((0.0, 0.425, 2.15), (0.76, 0.020, 0.78), ALUM_EXHAUST, bevel=0.006, segs=1, rot_euler_car=(0.24, 0.0, 0.0))

    # ---- 6. Molded HDPE fuel tank tucked neatly inside left frame rail with twin steel straps ----
    bm.rounded_box((-0.26, 0.505, -0.78), (0.36, 0.20, 1.12), RUBBER_REC, bevel=0.035, segs=2)
    for z_st in (-1.12, -0.44):
        bm.rounded_box((-0.26, 0.405, z_st), (0.37, 0.012, 0.042), ALUM_EXHAUST, bevel=0.002, segs=1)

    # ---- 7. Exhaust system: muffler, over-axle pipe, and rolled chrome tailpipe behind right rear wheel! ----
    # Oval aluminized muffler canister along right frame rail
    bm.rounded_box((0.26, 0.49, -1.05), (0.22, 0.15, 0.68), ALUM_EXHAUST, bevel=0.038, segs=2)
    # Exhaust pipe routing from engine -> muffler -> up over rear axle -> out behind right rear wheel
    ex_path = [
        (0.24, 0.49,  0.40),
        (0.26, 0.49, -0.72),
    ]
    bm.tube(ex_path, 0.032, ALUM_EXHAUST, sides=8)
    tail_path = [
        (0.26, 0.49, -1.38),
        (0.28, 0.56, -1.78),
        (0.32, 0.60, AXLE_R),
        (0.46, 0.48, -2.38),
        (0.72, 0.39, -2.62),
        (0.86, 0.365, -2.68),
    ]
    bm.tube(tail_path, 0.032, ALUM_EXHAUST, sides=10)
    # Rolled bright chrome slash-cut exhaust tip clearly visible behind the right rear wheel/bumper!
    bm.tube([(0.82, 0.372, -2.665), (0.945, 0.355, -2.725)], [0.044, 0.046], CHROME_REC, sides=14, cap0=True, cap1=False)
    # Dark soot interior of exhaust tip
    bm.tube([(0.86, 0.366, -2.685), (0.940, 0.356, -2.722)], 0.038, RUBBER_REC, sides=12, cap0=True, cap1=False)

    # ---- 8. Full-size spare tyre tucked horizontally under rear bed frame (behind rear axle!) ----
    if lod in ("full", "tv"):
        sp_prof = [
            (0.22, -0.12), (0.37, -0.13), (0.39, -0.08),
            (0.39,  0.08), (0.37,  0.13), (0.22,  0.12),
        ]
        bm.revolved(sp_prof, (0.0, 0.555, -2.62), (0.0, 1.0, 0.0), TYRE_REC, sides=16, smooth=True)

    return bm.finish(glb_node="underbody")
