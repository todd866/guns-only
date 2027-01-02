"""Twin squarish high-mounted engine nacelles, round intakes & nose gearboxes, wide ribbed
upturned IR-suppressor exhaust boxes, stub wings with flap gaps, pylons, 19-tube rocket pods
(with real recessed dark tubes), and inner auxiliary fuel tanks.
"""

from __future__ import annotations

import math
import bpy
from mathutils import Vector

from .surface import (
    BARE_METAL,
    EXHAUST_CAVITY,
    EXHAUST_METAL,
    GUNMETAL,
    LIGHT_GREEN,
    LIGHT_RED,
    OLIVE_DARK,
    OLIVE_SKIN,
    RUBBER_DARK,
    SEAL_BLK,
    STEEL_DARK,
    GunshipMesh,
    airfoil_ring_2d,
    lerp,
)


def _squarish_nacelle_ring(
    cx: float, cy: float, z: float, hw: float, hh: float, chamfer: float = 0.11,
    side: float = 1.0,
) -> list[tuple[float, float, float]]:
    """Squarish chamfered octagon nacelle cross-section (flat top/sides/bottom with 45-deg bevels)."""
    c = min(chamfer, hw * 0.42, hh * 0.42)
    pts2 = [
        (-hw + c, -hh),
        ( hw - c, -hh),
        ( hw,     -hh + c),
        ( hw,      hh - c),
        ( hw - c,  hh),
        (-hw + c,  hh),
        (-hw,      hh - c),
        (-hw,     -hh + c),
    ]
    # Slight inboard tuck on lower inner corner to hug the fuselage shoulder cleanly
    out = []
    for dx, dy in pts2:
        if side * dx < 0 and dy < 0:
            dx *= 0.84
        out.append((cx + dx, cy + dy, z))
    return out


def _build_rocket_pod_19(
    bm: GunshipMesh,
    cx: float, cy: float, z_rear: float, z_front: float,
    radius: float = 0.205,
    lod: str = "full",
) -> None:
    """Detailed 19-tube rocket launcher pod with real recessed dark launch tubes (1 + 6 + 12 hex)."""
    sides = 12 if lod == "full" else 10
    # Outer cylindrical launcher body + forward aerodynamic bezel lip + rear blast ring
    z_m = lerp(z_rear, z_front, 0.5)
    profile = [
        (radius * 0.72, z_rear - 0.04),
        (radius * 0.96, z_rear),
        (radius,        z_rear + 0.06),
        (radius,        z_front - 0.05),
        (radius * 0.98, z_front),
        (radius * 0.90, z_front + 0.015),
        (radius * 0.88, z_front - 0.06),   # inner recessed face lip!
    ]
    bm.revolved(profile, (cx, cy, 0.0), (0.0, 0.0, 1.0), OLIVE_DARK, sides=sides, smooth=True, cap0=True, cap1=False)
    # Dark recessed interior bulkhead behind the 19 launch tubes
    bm.revolved([(0.01, z_front - 0.075), (radius * 0.89, z_front - 0.075)],
                (cx, cy, 0.0), (0.0, 0.0, 1.0), EXHAUST_CAVITY, sides=sides, smooth=False)
    # Rear dark blast vent recessed face
    bm.revolved([(0.01, z_rear - 0.035), (radius * 0.73, z_rear - 0.035)],
                (cx, cy, 0.0), (0.0, 0.0, 1.0), EXHAUST_CAVITY, sides=sides, smooth=False)

    # Clamping bands & suspension lug saddles along pod body
    for bz in (lerp(z_rear, z_front, 0.25), lerp(z_rear, z_front, 0.75)):
        bm.revolved([(radius + 0.004, bz - 0.025), (radius + 0.011, bz - 0.018),
                     (radius + 0.011, bz + 0.018), (radius + 0.004, bz + 0.025)],
                    (cx, cy, 0.0), (0.0, 0.0, 1.0), STEEL_DARK, sides=sides, smooth=True)
    bm.box((cx, cy + radius + 0.015, z_m), (0.06, 0.035, 0.48), GUNMETAL, bevel=0.004, segs=1)

    # 19 REAL launch tubes in exact 1 + 6 + 12 hex pattern (each has outer rim + deep dark bore!)
    pitch = radius * 0.34
    t_rad = pitch * 0.44
    centers: list[tuple[float, float]] = [(0.0, 0.0)]
    for k in range(6):
        a = k * math.pi / 3.0
        centers.append((pitch * math.cos(a), pitch * math.sin(a)))
    for k in range(6):
        a0 = k * math.pi / 3.0
        a1 = (k + 1) * math.pi / 3.0
        p0 = (2.0 * pitch * math.cos(a0), 2.0 * pitch * math.sin(a0))
        p1 = (2.0 * pitch * math.cos(a1), 2.0 * pitch * math.sin(a1))
        centers.append(p0)
        centers.append(((p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5))

    t_sides = 6
    for dx, dy in centers:
        # Thin metallic hex launch-tube rim projecting from dark recessed front bulkhead
        bm.revolved(
            [(t_rad, z_front - 0.056), (t_rad * 0.88, z_front - 0.004)],
            (cx + dx, cy + dy, 0.0), (0.0, 0.0, 1.0), GUNMETAL, sides=t_sides, smooth=False,
        )


def _build_aux_tank(
    bm: GunshipMesh,
    cx: float, cy: float, z_rear: float, z_front: float,
    radius: float = 0.255,
    lod: str = "full",
) -> None:
    """Sleek auxiliary combat fuel tank on inner pylon: ogive nose, bands, filler cap, cruciform fins."""
    sides = 12 if lod == "full" else 10
    L = z_front - z_rear
    profile = [
        (0.018,         z_rear),
        (radius * 0.42, z_rear + L * 0.09),
        (radius * 0.80, z_rear + L * 0.20),
        (radius,        z_rear + L * 0.32),
        (radius,        z_front - L * 0.30),
        (radius * 0.82, z_front - L * 0.17),
        (radius * 0.44, z_front - L * 0.07),
        (0.016,         z_front),
    ]
    bm.revolved(profile, (cx, cy, 0.0), (0.0, 0.0, 1.0), OLIVE_SKIN, sides=sides, smooth=True, cap0=True, cap1=True)
    # Two external structural stiffening bands & filler cap on top
    for f in (0.36, 0.66):
        bz = lerp(z_rear, z_front, f)
        bm.revolved([(radius + 0.003, bz - 0.022), (radius + 0.009, bz - 0.016),
                     (radius + 0.009, bz + 0.016), (radius + 0.003, bz + 0.022)],
                    (cx, cy, 0.0), (0.0, 0.0, 1.0), OLIVE_DARK, sides=sides, smooth=True)
    bm.revolved([(0.042, 0.0), (0.042, 0.022), (0.032, 0.028)],
                (cx, cy + radius - 0.005, lerp(z_rear, z_front, 0.52)), (0.0, 1.0, 0.0), BARE_METAL, sides=8, cap1=True)
    # Four cruciform stabilizing tail fins at 45-degree X orientation
    fz0 = z_rear + 0.04
    fz1 = z_rear + 0.34
    for ang_deg in (45.0, 135.0, 225.0, 315.0):
        a = math.radians(ang_deg)
        ux, uy = math.cos(a), math.sin(a)
        vx, vy = -uy, ux
        t = 0.008
        r0 = radius * 0.25
        r1 = radius * 1.16
        # Thin bevelled fin loft
        fin_l = [
            (cx + ux * r0 + vx * t, cy + uy * r0 + vy * t, fz0),
            (cx + ux * r1 + vx * t, cy + uy * r1 + vy * t, fz0 + 0.04),
            (cx + ux * r1 + vx * t, cy + uy * r1 + vy * t, fz1 - 0.08),
            (cx + ux * r0 + vx * t, cy + uy * r0 + vy * t, fz1),
        ]
        fin_r = [
            (cx + ux * r0 - vx * t, cy + uy * r0 - vy * t, fz0),
            (cx + ux * r1 - vx * t, cy + uy * r1 - vy * t, fz0 + 0.04),
            (cx + ux * r1 - vx * t, cy + uy * r1 - vy * t, fz1 - 0.08),
            (cx + ux * r0 - vx * t, cy + uy * r0 - vy * t, fz1),
        ]
        bm.loft_rings([fin_l, fin_r], OLIVE_DARK, closed_ring=True, cap0=True, cap1=True, smooth=False)


def build_propulsion_and_wings(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> bpy.types.Object:
    """Build twin engine nacelles, circular intakes, nose gearboxes, ribbed upturned IR exhausts,
    oil-cooler deck, stub wings with flap gaps, wingtip nav-light pods, pylons, rocket pods & tanks."""
    bm = GunshipMesh("body_propulsion", lod=lod, collection=collection)

    # =========================================================================
    # 1. TWIN SQUARISH HIGH-MOUNTED ENGINE NACELLES + INTAKES + RIBBED UPTURNED EXHAUSTS
    # =========================================================================
    for s in (-1.0, 1.0):
        nx = s * 1.01
        ny = 0.43

        # Main angular squarish nacelle shell (Z = +0.58 nose gearbox -> Z = -2.35 exhaust transition)
        # (z, cx, cy, hw, hh, chamfer)
        nac_st = [
            ( 0.54, s * 0.96, 0.42, 0.36, 0.36, 0.14),   # forward collar behind intake ring
            ( 0.25, s * 1.01, 0.44, 0.44, 0.43, 0.12),   # nose gearbox step widens
            (-0.40, s * 1.04, 0.45, 0.46, 0.45, 0.11),   # main turbine cowling (squarish!)
            (-1.28, s * 1.03, 0.44, 0.46, 0.44, 0.11),   # aft turbine bay
            (-1.82, s * 0.99, 0.42, 0.43, 0.38, 0.10),   # exhaust plenum neck
            (-2.32, s * 0.96, 0.40, 0.41, 0.30, 0.08),   # exhaust box join
        ]
        n_rings = [_squarish_nacelle_ring(cx, cy, z, hw, hh, ch, side=s) for z, cx, cy, hw, hh, ch in nac_st]
        bm.loft_rings(n_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=False)

        # Forward nose-gearbox cowling shroud + sculpted structural mounting pylon into fuselage
        bm.box((s * 0.62, 0.42, -0.58), (0.42, 0.56, 2.20), OLIVE_DARK, bevel=0.018, segs=1)

        # Round forward engine intake: rolled outer lip, deep dark inner duct, central particle-separator bullet cone!
        int_sides = 12 if lod == "full" else 10
        intake_outer = [
            (0.365, 0.50),
            (0.355, 0.62),
            (0.325, 0.69),
            (0.285, 0.715),  # crisp leading lip
        ]
        bm.revolved(intake_outer, (s * 0.96, 0.42, 0.0), (0.0, 0.0, 1.0), OLIVE_DARK, sides=int_sides, smooth=True, outward=True)
        # Inner dark intake throat wall facing INWARD toward central axis!
        intake_inner = [
            (0.264, 0.700),
            (0.252, 0.660),
            (0.245, 0.46),
        ]
        bm.revolved(intake_inner, (s * 0.96, 0.42, 0.0), (0.0, 0.0, 1.0), EXHAUST_CAVITY, sides=int_sides, smooth=True, outward=False)
        # Bare metallic anti-ice leading lip ring right at the intake mouth
        bm.revolved([(0.302, 0.695), (0.286, 0.718), (0.264, 0.704)],
                    (s * 0.96, 0.42, 0.0), (0.0, 0.0, 1.0), BARE_METAL, sides=int_sides, smooth=True, outward=True)
        # Deep dark compressor face backing inside the intake
        bm.revolved([(0.01, 0.46), (0.25, 0.46)],
                    (s * 0.96, 0.42, 0.0), (0.0, 0.0, 1.0), EXHAUST_CAVITY, sides=int_sides, smooth=False, cap1=True)
        # Central bullet fairing / inlet particle separator cone + 4 radial stator struts!
        bullet = [
            (0.145, 0.46), (0.142, 0.58), (0.125, 0.68), (0.085, 0.76), (0.032, 0.81), (0.005, 0.825),
        ]
        bm.revolved(bullet, (s * 0.96, 0.42, 0.0), (0.0, 0.0, 1.0), GUNMETAL, sides=10, smooth=True, cap1=True)
        for k in range(4):
            a = k * math.pi * 0.5 + math.pi * 0.25
            bm.strut(
                (s * 0.96 + 0.12 * math.cos(a), 0.42 + 0.12 * math.sin(a), 0.55),
                (s * 0.96 + 0.25 * math.cos(a), 0.42 + 0.25 * math.sin(a), 0.55),
                0.014, 0.045, recipe=STEEL_DARK, bevel=0.002,
            )

        # Nacelle side maintenance cowling panel (hinged upward, with 2 mm dark seam & latches) + louvers
        bm.raised_hatch((s * 1.495, 0.44, -0.58), (s, 0.0, 0.0), (0.0, 0.0, 1.0),
                        1.18, 0.48, depth=0.010, gap=0.003, recipe=OLIVE_SKIN, hinges=3)
        bm.louver_bank((s * 1.495, 0.44, -1.48), (s, 0.0, 0.0), (0.0, 0.0, 1.0), 0.42, 0.26, count=5)
        # Small upper nacelle oil-cooler scoop
        bm.box((s * 1.04, 0.90, -0.35), (0.24, 0.08, 0.42), OLIVE_DARK, bevel=0.008, segs=1)
        bm.quad([(s * 0.94, 0.87, -0.14), (s * 1.14, 0.87, -0.14), (s * 1.14, 0.93, -0.14), (s * 0.94, 0.93, -0.14)],
                EXHAUST_CAVITY, smooth=False, out_dir=(0.0, 0.0, 1.0))

        # ---- WIDE, RIBBED, UPTURNED IR-SUPPRESSOR EXHAUST BOX (real dark cavity + diffuser ribs!) ----
        # Outer tapered upturned shroud running from Z = -2.28 to Z = -2.86, canted slightly up (+10 deg) and out (+8 deg)
        ex_r0 = [
            (s * 0.58, 0.14, -2.26), (s * 1.38, 0.14, -2.26),
            (s * 1.40, 0.68, -2.26), (s * 0.58, 0.68, -2.26),
        ]
        ex_r1 = [
            (s * 0.60, 0.24, -2.82), (s * 1.48, 0.26, -2.80),
            (s * 1.50, 0.66, -2.76), (s * 0.62, 0.66, -2.78),
        ]
        ex_inner = [
            (s * 0.64, 0.28, -2.78), (s * 1.44, 0.30, -2.76),
            (s * 1.46, 0.62, -2.72), (s * 0.66, 0.62, -2.74),
        ]
        ex_deep = [
            (s * 0.66, 0.22, -2.36), (s * 1.36, 0.22, -2.36),
            (s * 1.38, 0.60, -2.36), (s * 0.66, 0.60, -2.36),
        ]
        if s < 0:
            ex_r0 = list(reversed(ex_r0))
            ex_r1 = list(reversed(ex_r1))
            ex_inner = list(reversed(ex_inner))
            ex_deep = list(reversed(ex_deep))
        # Outer olive/soot-darkened suppressor shroud
        bm.loft_rings([ex_r0, ex_r1], OLIVE_DARK, closed_ring=True, cap0=True, cap1=False, smooth=False)
        # Bevelled metallic exhaust rim + deep dark inner cavity walls + dark backplate!
        bm.loft_rings([ex_r1, ex_inner], EXHAUST_METAL, closed_ring=True, cap0=False, cap1=False, smooth=False)
        bm.loft_rings([ex_inner, ex_deep], EXHAUST_CAVITY, closed_ring=True, cap0=False, cap1=True, smooth=False)

        # 4 horizontal ribbed diffuser vanes + 2 vertical support ribs spanning the upturned opening!
        for k in range(4):
            f = (k + 1) / 5.0
            vy = lerp(0.28, 0.62, f)
            vz = lerp(-2.79, -2.73, f)
            bm.strut((s * 0.64, vy, vz), (s * 1.46, vy + 0.01, vz + 0.02),
                     0.016, 0.075, recipe=EXHAUST_METAL, bevel=0.0)
        for k in range(2):
            f = (k + 1) / 3.0
            vx = s * lerp(0.65, 1.45, f)
            bm.strut((vx, 0.27, -2.77), (vx, 0.63, -2.73),
                     0.018, 0.060, recipe=EXHAUST_METAL, bevel=0.0)
        # Ribbed heat-shield corrugations along the top of the exhaust box
        for k in range(4):
            f = k / 3.0
            rz = lerp(-2.34, -2.74, f)
            bm.strut((s * 0.64, 0.685, rz), (s * 1.45, 0.680, rz + 0.01),
                     0.014, 0.014, recipe=STEEL_DARK, bevel=0.0)

    # Dorsal transmission oil-cooler louver deck between the two engine nacelles (visible from behind!)
    bm.louver_bank((0.0, 1.09, -1.05), (0.0, 1.0, -0.18), (1.0, 0.0, 0.0), 0.56, 0.62, count=6)
    # APU exhaust port on right aft flank
    bm.revolved([(0.072, 0.0), (0.072, 0.06), (0.056, 0.06), (0.056, -0.02)],
                (0.54, 0.20, -1.76), (0.9, 0.1, -0.4), EXHAUST_METAL, sides=8, smooth=True)

    # =========================================================================
    # 2. STUB WINGS (airfoil section, dihedral, trailing-edge flap gaps, wingtip nav-light pods)
    # =========================================================================
    wing_prof = airfoil_ring_2d(n_side=5, thick=0.14, camber=0.018)

    for s in (-1.0, 1.0):
        # Wing stations: (x_abs, y_mid, z_le, z_te, incidence_deg)
        w_st = [
            (0.62, -0.22,  0.28, -1.24, 3.0),   # root fillet inside fuselage/cheek
            (0.95, -0.24,  0.24, -1.20, 2.5),   # root transition
            (1.43, -0.27,  0.14, -1.12, 2.0),   # inner pylon station
            (2.24, -0.31, -0.02, -1.00, 1.5),   # outer pylon station
            (2.68, -0.33, -0.10, -0.94, 1.0),   # wingtip pod join
        ]
        w_rings = []
        for x_abs, ym, zle, zte, inc_deg in w_st:
            chord = zle - zte
            inc = math.radians(inc_deg)
            ci, si = math.cos(inc), math.sin(inc)
            ring = []
            for u, yt in wing_prof:
                # Local chord coord: u=0 LE -> u=1 TE
                dz_l = (0.35 - u) * chord
                dy_l = yt * chord
                # Pitch leading edge up by incidence
                dz = dz_l * ci - dy_l * si
                dy = dz_l * si + dy_l * ci
                ring.append((s * x_abs, ym + dy, lerp(zle, zte, 0.35) + dz))
            if s < 0:
                ring = list(reversed(ring))
            w_rings.append(ring)
        bm.loft_rings(w_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=True)

        # Crisp trailing-edge flap / elevon separation gap + 3 flap hinge fairings under trailing edge!
        bm.strut((s * 0.98, -0.24, -0.96), (s * 2.62, -0.32, -0.78), 0.008, 0.14, recipe=SEAL_BLK, bevel=0.001)
        for fx in (1.12, 1.82, 2.50):
            f_frac = (fx - 0.95) / (2.68 - 0.95)
            fy = lerp(-0.24, -0.33, f_frac)
            fz = lerp(-1.14, -0.92, f_frac)
            bm.box((s * fx, fy - 0.045, fz), (0.045, 0.065, 0.28), OLIVE_DARK, bevel=0.008, segs=1)

        # Wingtip navigation light & sensor pod (exact alignment with loc_light_red/green at (+/-2.83, -0.31, +0.10)!)
        bm.box((s * 2.75, -0.31, -0.46), (0.14, 0.18, 1.12), OLIVE_SKIN, bevel=0.018, segs=2)
        # Forward sculpted light housing shroud + real glowing coloured nav-light lens (`light_red` / `light_green`)
        bm.box((s * 2.76, -0.31, 0.06), (0.13, 0.15, 0.16), GUNMETAL, bevel=0.012, segs=1)
        lamp_mat = LIGHT_RED if s < 0 else LIGHT_GREEN
        bm.revolved(
            [(0.046, -0.02), (0.048, 0.02), (0.036, 0.048), (0.010, 0.058)],
            (s * 2.79, -0.31, 0.10), (s * 0.55, 0.0, 0.84), lamp_mat, sides=10, smooth=True, cap1=True,
        )
        # Rear wingtip warning sensor dome
        bm.revolved([(0.044, 0.0), (0.040, 0.04), (0.016, 0.065)],
                    (s * 2.75, -0.31, -1.02), (0.0, 0.0, -1.0), RUBBER_DARK, sides=8, smooth=True, cap1=True)

        # =====================================================================
        # 3. TWO SWEPT PYLONS PER SIDE + OUTER 19-TUBE ROCKET POD + INNER AUX TANK
        # =====================================================================
        for px, is_outer in ((1.43, False), (2.24, True)):
            f_frac = (px - 0.95) / (2.68 - 0.95)
            wy = lerp(-0.24, -0.33, f_frac)
            # Swept aerodynamic pylon blade from wing belly down to ejector rack
            p_top = [
                (s * (px - 0.042), wy - 0.02, -0.06),
                (s * (px + 0.042), wy - 0.02, -0.06),
                (s * (px + 0.036), wy - 0.02, -0.94),
                (s * (px - 0.036), wy - 0.02, -0.94),
            ]
            p_bot = [
                (s * (px - 0.048), wy - 0.34,  0.02),
                (s * (px + 0.048), wy - 0.34,  0.02),
                (s * (px + 0.042), wy - 0.34, -0.84),
                (s * (px - 0.042), wy - 0.34, -0.84),
            ]
            if s < 0:
                p_top = list(reversed(p_top))
                p_bot = list(reversed(p_bot))
            bm.loft_rings([p_top, p_bot], OLIVE_DARK, closed_ring=True, cap0=True, cap1=True, smooth=False)
            # Ejector rack & lateral sway braces
            bm.box((s * px, wy - 0.38, -0.42), (0.12, 0.075, 0.94), GUNMETAL, bevel=0.008, segs=1)
            for swz in (-0.16, -0.68):
                for sws in (-1.0, 1.0):
                    bm.strut((s * (px + sws * 0.04), wy - 0.40, swz),
                             (s * (px + sws * 0.13), wy - 0.49, swz), 0.016, 0.018, recipe=STEEL_DARK)

            if is_outer:
                # Outer pylon: 19-tube rocket pod (hugs pylon rack tightly, muzzle at Z = +0.44!)
                _build_rocket_pod_19(bm, s * px, wy - 0.585, z_rear=-1.24, z_front=0.44, radius=0.205, lod=lod)
            else:
                # Inner pylon: sleek auxiliary combat fuel tank with bands & cruciform fins!
                _build_aux_tank(bm, s * px, wy - 0.635, z_rear=-1.58, z_front=0.72, radius=0.250, lod=lod)

    return bm.finish(glb_node="body", origin_body=(0.0, 0.0, 0.0))
