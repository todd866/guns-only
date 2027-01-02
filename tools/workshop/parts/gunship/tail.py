"""Slim flat-slab tail boom with dorsal drive-shaft spine and ventral bulge, swept airfoil vertical
fin with crisp trailing edge & tail-rotor gearbox, articulated `tailplane` stabilator with hinge,
and narrow-X four-blade scissor `tail_rotor`.
"""

from __future__ import annotations

import math
import bpy

from .surface import (
    BARE_METAL,
    BLADE_DARK,
    BLADE_EDGE,
    GUNMETAL,
    LIGHT_WHITE,
    OLIVE_DARK,
    OLIVE_SKIN,
    RUBBER_DARK,
    SEAL_BLK,
    STEEL_DARK,
    GunshipMesh,
    airfoil_ring_2d,
    lerp,
    slab_fuselage_section,
)


def build_tail_assembly(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Build tail boom, dorsal spine, ventral bulge, vertical fin, gearbox, stabilator & tail rotor."""
    bm_boom = GunshipMesh("body_tail", lod=lod, collection=collection)

    # =========================================================================
    # 1. SLIM FLAT-SLAB TAIL BOOM (Z = -2.45 -> -9.05) + DORSAL DRIVE-SHAFT SPINE + VENTRAL BULGE
    # =========================================================================
    # (z, hw_bot, hw_mid, hw_top, y_keel, y_chine, y_shoulder, y_top, keel_flat)
    boom_st = [
        (-2.55, 0.36, 0.42, 0.33, -0.56, -0.44,  0.34,  0.48, 0.18),
        (-3.20, 0.28, 0.33, 0.25, -0.48, -0.38,  0.22,  0.34, 0.14),
        (-4.50, 0.22, 0.26, 0.20, -0.42, -0.33,  0.12,  0.22, 0.11),
        (-6.20, 0.17, 0.20, 0.16, -0.38, -0.30,  0.04,  0.12, 0.09),
        (-7.45, 0.15, 0.18, 0.14, -0.36, -0.28, -0.02,  0.06, 0.08),
        (-8.60, 0.13, 0.16, 0.12, -0.36, -0.28, -0.04,  0.04, 0.07),
        (-9.18, 0.09, 0.11, 0.08, -0.34, -0.27, -0.06,  0.02, 0.04),
    ]
    bm_boom.loft_rings([slab_fuselage_section(*st) for st in boom_st],
                       OLIVE_SKIN, closed_ring=True, cap0=False, cap1=True, smooth=False)

    # Raised trapezoidal dorsal drive-shaft cover spine running cleanly along the entire boom!
    spine_st = [
        (-2.48, 0.15, 0.16, 0.11,  0.34,  0.38,  0.54,  0.58, 0.08),
        (-3.40, 0.13, 0.14, 0.09,  0.24,  0.28,  0.42,  0.46, 0.07),
        (-5.20, 0.11, 0.12, 0.08,  0.12,  0.15,  0.28,  0.31, 0.06),
        (-7.35, 0.10, 0.11, 0.07,  0.02,  0.05,  0.18,  0.21, 0.05),
        (-7.90, 0.10, 0.11, 0.07,  0.00,  0.03,  0.16,  0.19, 0.05),
    ]
    bm_boom.loft_rings([slab_fuselage_section(*st) for st in spine_st],
                       OLIVE_DARK, closed_ring=True, cap0=True, cap1=True, smooth=False)
    # Flush hinge/access seam bands wrapping cleanly around the dorsal drive-shaft cover (never protruding!)
    for sz in (-3.30, -4.30, -5.30, -6.30, -7.20):
        f = (sz - (-2.48)) / (-7.35 - (-2.48))
        sy = lerp(0.51, 0.16, f)
        sw = lerp(0.27, 0.21, f)
        bm_boom.box((0.0, sy, sz), (sw, 0.075, 0.008), SEAL_BLK, bevel=0.001, segs=1)

    # Ventral electronics / tail-boom transition bulge (iconic underside contour behind engine bay!)
    bulge_st = [
        (-2.45, 0.18, 0.22, 0.20, -0.60, -0.56, -0.44, -0.40, 0.10),
        (-3.10, 0.20, 0.24, 0.22, -0.64, -0.58, -0.40, -0.36, 0.12),
        (-3.90, 0.17, 0.20, 0.18, -0.58, -0.52, -0.36, -0.32, 0.10),
        (-4.65, 0.10, 0.12, 0.11, -0.46, -0.42, -0.34, -0.32, 0.06),
    ]
    bm_boom.loft_rings([slab_fuselage_section(*st) for st in bulge_st],
                       OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=False)

    # Boom-mounted antennas (towel-bar HF antenna on right side, vertical VHF blade, chaff dispenser box on left)
    bm_boom.tube([(0.23, -0.10, -3.55), (0.34, -0.10, -3.62), (0.30, -0.12, -5.45), (0.19, -0.12, -5.52)],
                 0.010, STEEL_DARK, sides=6)
    bm_boom.box((-0.24, -0.12, -4.45), (0.10, 0.18, 0.56), OLIVE_DARK, bevel=0.008, segs=1)
    bm_boom.box((0.0, 0.34, -5.05), (0.016, 0.28, 0.16), RUBBER_DARK, bevel=0.003, segs=1,
                rot_body=(math.radians(-18.0), 0.0, 0.0))
    # Tail boom aft inspection hatch on both sides
    for s in (-1.0, 1.0):
        bm_boom.raised_hatch((s * 0.205, -0.14, -5.85), (s, 0.0, 0.0), (0.0, 0.0, 1.0),
                             0.44, 0.22, depth=0.006, gap=0.0025, recipe=OLIVE_SKIN, hinges=2)

    # =========================================================================
    # 2. SWEPT VERTICAL FIN WITH AIRFOIL THICKNESS, CRISP TRAILING EDGE,
    #    TAIL-ROTOR GEARBOX FAIRING & FIN-TIP WHITE STROBE HOUSING
    # =========================================================================
    fin_prof = airfoil_ring_2d(n_side=5, thick=0.14, camber=0.0)
    # Fin span stations: (y, z_le, z_te, max_thick_scale)
    fin_st = [
        (-0.34, -7.42, -9.14, 1.00),
        ( 0.08, -7.68, -9.18, 0.96),
        ( 0.95, -8.12, -9.32, 0.92),
        ( 1.72, -8.46, -9.44, 0.90),
        ( 2.04, -8.60, -9.48, 0.72),
    ]
    f_rings = []
    for fy, zle, zte, t_sc in fin_st:
        chord = zle - zte
        ring = []
        for u, xt in fin_prof:
            z = lerp(zle, zte, u)
            x = xt * chord * t_sc
            ring.append((x, fy, z))
        f_rings.append(ring)
    bm_boom.loft_rings(f_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=True)
    # Sculpted rounded fin tip cap & white anti-collision strobe housing at loc_light_white (0, 2.06, -8.97)
    bm_boom.box((0.0, 2.05, -9.02), (0.14, 0.07, 0.86), OLIVE_DARK, bevel=0.016, segs=2)
    bm_boom.revolved(
        [(0.048, 0.0), (0.046, 0.032), (0.032, 0.056), (0.008, 0.068)],
        (0.0, 2.06, -8.97), (0.0, 1.0, 0.0), LIGHT_WHITE, sides=10, smooth=True, cap1=True,
    )
    # Tail-fin dorsal drive-shaft fairing running up the fin leading edge to the tail-rotor gearbox
    bm_boom.tube([(0.0, 0.14, -7.70), (0.0, 1.72, -8.46)], [0.095, 0.082], OLIVE_DARK, sides=8)

    # Tail-rotor 90-degree gearbox housing protruding on the LEFT (-X) side of the upper fin!
    # Exact hub center is (-0.42, 1.76, -8.70)
    gb_prof = [
        (0.16,  0.10),
        (0.18, -0.02),
        (0.17, -0.18),
        (0.13, -0.26),
        (0.09, -0.32),
        (0.065, -0.38),
    ]
    bm_boom.revolved(gb_prof, (0.0, 1.76, -8.70), (1.0, 0.0, 0.0), OLIVE_DARK, sides=10, smooth=True, cap0=True, cap1=True)
    # Gearbox cooling fins & right-side counterweight fairing dome
    bm_boom.revolved([(0.15, 0.0), (0.13, 0.08), (0.07, 0.14), (0.01, 0.16)],
                     (0.08, 1.76, -8.70), (1.0, 0.0, 0.0), GUNMETAL, sides=10, smooth=True, cap1=True)

    # Stabilator pivot hinge fairings & hydraulic actuator fairing on the lower fin sides
    for s in (-1.0, 1.0):
        bm_boom.box((s * 0.16, -0.08, -8.16), (0.09, 0.16, 0.68), OLIVE_DARK, bevel=0.016, segs=1)
        bm_boom.revolved([(0.045, 0.0), (0.045, 0.09)],
                         (s * 0.18, -0.08, -8.10), (s, 0.0, 0.0), STEEL_DARK, sides=10, smooth=True, cap1=True)

    boom_obj = bm_boom.finish(glb_node="body", origin_body=(0.0, 0.0, 0.0))

    # =========================================================================
    # 3. `tailplane` — ARTICULATED STABILATOR (pivot (0, -0.08, -8.10))
    #    Real symmetric airfoil section, swept tips, endplates, and hinge seam!
    # =========================================================================
    tp_pivot = (0.0, -0.08, -8.10)
    bm_tp = GunshipMesh("tailplane", lod=lod, collection=collection)
    tp_prof = airfoil_ring_2d(n_side=5, thick=0.12, camber=0.0)
    # Span stations across full stabilator (-1.72 .. +1.72 m)
    tp_st = [
        (-1.72, -0.08, -7.88, -8.74, 0.85),
        (-1.55, -0.08, -7.82, -8.78, 1.00),
        (-0.22, -0.08, -7.78, -8.80, 1.00),
        ( 0.22, -0.08, -7.78, -8.80, 1.00),
        ( 1.55, -0.08, -7.82, -8.78, 1.00),
        ( 1.72, -0.08, -7.88, -8.74, 0.85),
    ]
    tp_rings = []
    for tx, ty, zle, zte, tsc in tp_st:
        chord = zle - zte
        ring = []
        for u, yt in tp_prof:
            ring.append((tx, ty + yt * chord * tsc, lerp(zle, zte, u)))
        tp_rings.append(ring)
    bm_tp.loft_rings(tp_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=True)
    # Tip edge fairings + central hinge collar & balance horns
    for s in (-1.0, 1.0):
        bm_tp.box((s * 1.72, -0.08, -8.32), (0.025, 0.095, 0.84), OLIVE_DARK, bevel=0.008, segs=1)
        # Leading-edge anti-erosion strip
        bm_tp.strut((s * 0.24, -0.08, -7.80), (s * 1.66, -0.08, -7.85), 0.028, 0.030, recipe=BARE_METAL, bevel=0.004)
    bm_tp.box((0.0, -0.08, -8.10), (0.36, 0.14, 0.42), OLIVE_DARK, bevel=0.014, segs=1)
    tp_obj = bm_tp.finish(glb_node="tailplane", origin_body=tp_pivot)

    # =========================================================================
    # 4. `tail_rotor` — NARROW-X FOUR-BLADE SCISSOR ROTOR (pivot (-0.42, 1.76, -8.70))
    #    Two 2-blade teetering pairs set at 0 deg and 55 deg, staggered axially in X!
    # =========================================================================
    tr_pivot = (-0.42, 1.76, -8.70)
    bm_tr = GunshipMesh("tail_rotor", lod=lod, collection=collection)
    tr_prof = airfoil_ring_2d(n_side=4, thick=0.12, camber=0.015)

    # Central tail-rotor hub shaft, pitch spider & aerodynamic spinner cap
    bm_tr.revolved(
        [(0.060, 0.08), (0.082, 0.04), (0.088, -0.05), (0.072, -0.10), (0.042, -0.13), (0.008, -0.145)],
        tr_pivot, (1.0, 0.0, 0.0), GUNMETAL, sides=10, smooth=True, cap0=True, cap1=True,
    )

    # Two pairs: pair 0 at 0/180 deg (inboard x_off = +0.028), pair 1 at 55/235 deg (outboard x_off = -0.036)!
    for pair_idx, (base_deg, x_off) in enumerate(((0.0, 0.028), (55.0, -0.036))):
        # Teetering yoke bar connecting the opposite blades
        ang_r = math.radians(base_deg)
        cy_d, cz_d = math.cos(ang_r), math.sin(ang_r)
        p_a = (tr_pivot[0] + x_off, tr_pivot[1] - cy_d * 0.28, tr_pivot[2] - cz_d * 0.28)
        p_b = (tr_pivot[0] + x_off, tr_pivot[1] + cy_d * 0.28, tr_pivot[2] + cz_d * 0.28)
        bm_tr.strut(p_a, p_b, 0.052, 0.072, recipe=STEEL_DARK, bevel=0.008)

        # Build each of the 2 blades in this scissor pair
        for sign in (-1.0, 1.0):
            th = math.radians(base_deg + (0.0 if sign > 0 else 180.0))
            ry_u, rz_u = math.cos(th), math.sin(th)       # spanwise outward unit vector (in Y-Z plane)
            cy_u, cz_u = -rz_u, ry_u                      # chordwise unit vector (LE -> TE)
            # Pitch link rod from spider to blade pitch horn
            horn = (tr_pivot[0] + x_off, tr_pivot[1] + ry_u * 0.16 + cy_u * 0.06, tr_pivot[2] + rz_u * 0.16 + cz_u * 0.06)
            spider = (tr_pivot[0] - 0.09, tr_pivot[1] + ry_u * 0.08 + cy_u * 0.06, tr_pivot[2] + rz_u * 0.08 + cz_u * 0.06)
            bm_tr.tube([spider, horn], 0.009, BARE_METAL, sides=6)

            # Blade root cuff + twisted cambered airfoil blade to r = 1.40 m!
            stations = [(0.24, 0.19, 10.0), (0.38, 0.21, 9.0), (0.92, 0.21, 6.0), (1.36, 0.20, 4.0), (1.40, 0.17, 4.0)]
            b_rings = []
            for r, chord, pitch_deg in stations:
                pa = math.radians(pitch_deg)
                cp, sp = math.cos(pa), math.sin(pa)
                ring = []
                for u, xt in tr_prof:
                    dc = (0.35 - u) * chord
                    dt = xt * chord
                    # Pitch rotation around span axis (tilts blade into X thrust direction)
                    x_loc = dc * sp + dt * cp
                    c_loc = dc * cp - dt * sp
                    px = tr_pivot[0] + x_off + x_loc
                    py = tr_pivot[1] + ry_u * r + cy_u * c_loc
                    pz = tr_pivot[2] + rz_u * r + cz_u * c_loc
                    ring.append((px, py, pz))
                b_rings.append(ring)
            bm_tr.loft_rings(b_rings, BLADE_DARK, closed_ring=True, cap0=True, cap1=True, smooth=True)
            # Pale leading-edge strip along outer 75% of tail blade
            bm_tr.strut(
                (tr_pivot[0] + x_off + 0.015, tr_pivot[1] + ry_u * 0.35 + cy_u * 0.075, tr_pivot[2] + rz_u * 0.35 + cz_u * 0.075),
                (tr_pivot[0] + x_off + 0.010, tr_pivot[1] + ry_u * 1.38 + cy_u * 0.068, tr_pivot[2] + rz_u * 1.38 + cz_u * 0.068),
                0.016, 0.028, recipe=BLADE_EDGE, bevel=0.003,
            )

    tr_obj = bm_tr.finish(
        glb_node="tail_rotor",
        origin_body=tr_pivot,
        extras={"axis": [1.0, 0.0, 0.0], "min_deg": 0.0, "max_deg": 360.0},
    )

    return [boom_obj, tp_obj, tr_obj]
