"""Main rotor head, mast & radar dome, twisted/drooped/swept main blades (`blade_1..4`),
nose dual-turret `optics`, chin autocannon `mount`, main landing gear (`leg_main_l/r`,
`wheel_main_l/r`), and tail landing gear (`leg_tail`, `wheel_tail`).
"""

from __future__ import annotations

import math
import bpy
from mathutils import Vector

from .surface import (
    BARE_METAL,
    BLADE_DARK,
    BLADE_EDGE,
    CHROME_ROD,
    EXHAUST_CAVITY,
    GUNMETAL,
    OLIVE_DARK,
    OLIVE_SKIN,
    RADOME_SKIN,
    RUBBER_DARK,
    SEAL_BLK,
    STEEL_DARK,
    TYRE_MAT,
    VISOR_GLASS,
    GunshipMesh,
    airfoil_ring_2d,
    lerp,
)


def build_mast_and_rotor(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Build `mast` (stationary mast, lower swashplate, radar dome), `rotor` (hub, pitch links,
    dampers, cuffs, rotating swashplate), and `blade_1..blade_4` (airfoil, 8 deg twist, 0.50 m
    droop at rest, 20 deg swept tip, pale leading edge)."""
    mast_x, hub_y, mast_z = 0.0, 1.697, 0.373
    lean = math.radians(3.0)  # 3 deg forward mast tilt (matches rotors.rs LEAN & existing gunship.py)
    sl, cl = math.sin(lean), math.cos(lean)

    # =========================================================================
    # 1. `mast` — STATIONARY MAST FAIRING, LOWER SWASHPLATE, RADAR DOME ON MAST
    # =========================================================================
    bm_mast = GunshipMesh("mast", lod=lod, collection=collection)
    sides = 12 if lod == "full" else 8

    # Stationary lower transmission housing collar & ribbed rubber boot (y = 1.05 .. 1.48)
    bm_mast.revolved(
        [(0.34, 1.02), (0.31, 1.18), (0.24, 1.28), (0.22, 1.38), (0.17, 1.44)],
        (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), GUNMETAL, sides=sides, smooth=True, cap0=True, cap1=True,
    )
    # Stationary lower swashplate ring + 3 hydraulic servo actuator rods climbing from transmission deck!
    bm_mast.revolved(
        [(0.17, 1.38), (0.31, 1.40), (0.33, 1.43), (0.31, 1.46), (0.17, 1.47)],
        (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), STEEL_DARK, sides=sides, smooth=True,
    )
    for ang_deg in (40.0, 160.0, 280.0):
        a = math.radians(ang_deg)
        ux, uz = math.cos(a), math.sin(a)
        bm_mast.tube([(ux * 0.29, 1.06, mast_z + uz * 0.29), (ux * 0.28, 1.41, mast_z + uz * 0.28)],
                     0.024, GUNMETAL, sides=6)
        bm_mast.tube([(ux * 0.28, 1.30, mast_z + uz * 0.28), (ux * 0.28, 1.42, mast_z + uz * 0.28)],
                     0.014, CHROME_ROD, sides=6)

    # Upper radar mast post rising through rotor hub to the radar dome (y = 1.72 .. 2.26)
    bm_mast.revolved(
        [(0.135, 1.06), (0.135, 1.76), (0.125, 1.98), (0.165, 2.16), (0.24, 2.24)],
        (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), GUNMETAL, sides=sides, smooth=True, cap0=True, cap1=True,
    )
    # Radar dome above on its mast (height ~4.43 m from ground: Y = 2.22..2.65 m, diameter ~1.36 m)
    # Crisp faceted/fluted radome profile with mounting flange, cooling slots & upper dielectric cap!
    dome_prof = [
        (0.24, 2.22),
        (0.50, 2.26),
        (0.66, 2.34),
        (0.68, 2.41),  # equator lip with bolt seam!
        (0.64, 2.49),
        (0.46, 2.58),
        (0.18, 2.64),
        (0.01, 2.655),
    ]
    bm_mast.revolved(dome_prof, (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), RADOME_SKIN, sides=14 if lod == "full" else 10,
                     smooth=True, cap1=True)
    # Equator dark seal band + 8 vertical structural ribs / sensor bays on the radome lower collar!
    bm_mast.revolved([(0.682, 2.398), (0.685, 2.410), (0.682, 2.422)],
                     (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), SEAL_BLK, sides=14 if lod == "full" else 10, smooth=True)
    for k in range(8):
        a = k * math.pi * 0.25
        ux, uz = math.cos(a), math.sin(a)
        bm_mast.strut((ux * 0.24, 2.22, mast_z + uz * 0.24), (ux * 0.56, 2.29, mast_z + uz * 0.56),
                      0.036, 0.028, recipe=OLIVE_DARK, bevel=0.0)
    # Lower radar-mast electronics collar / cooling ring right above rotor hub (Y = 2.02..2.18)
    bm_mast.revolved([(0.20, 2.04), (0.23, 2.06), (0.23, 2.16), (0.19, 2.19)],
                     (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), OLIVE_DARK, sides=sides, smooth=False)

    mast_obj = bm_mast.finish(glb_node="mast", origin_body=(0.0, 0.0, 0.0))

    # =========================================================================
    # 2. `rotor` — HUB, ROTATING SWASHPLATE, PITCH LINKS, DAMPERS, BLADE CUFFS
    # =========================================================================
    hub_pivot = (mast_x, hub_y, mast_z)
    bm_rotor = GunshipMesh("rotor", lod=lod, collection=collection)

    # Rotating upper swashplate star (just below hub at y = 1.49..1.56) + scissor drive links
    bm_rotor.revolved(
        [(0.16, 1.48), (0.31, 1.495), (0.32, 1.53), (0.29, 1.555), (0.16, 1.56)],
        (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), STEEL_DARK, sides=sides, smooth=True,
    )
    # Heavy 4-arm forged hub center body + upper cap dome (reaches ~y = 2.02..2.12 -> 3.90 m above ground!)
    bm_rotor.revolved(
        [(0.19, 1.56), (0.38, 1.62), (0.42, 1.70), (0.40, 1.79), (0.31, 1.85), (0.20, 1.88)],
        (mast_x, 0.0, mast_z), (0.0, 1.0, 0.0), GUNMETAL, sides=sides, smooth=True, cap0=True, cap1=True,
    )

    def rotor_pt(i: int, r: float, w: float = 0.0, h_off: float = 0.0) -> tuple[float, float, float]:
        """Point in body axes for blade index i (0=-Z aft, 1=+X right, 2=+Z fwd, 3=-X left),
        including 3 deg forward mast tilt (`LEAN`)."""
        t = i * math.pi * 0.5
        # Local in-plane direction along blade i:
        # i=0: (0, +sl, -cl), i=1: (+1, 0, 0), i=2: (0, -sl, +cl), i=3: (-1, 0, 0)
        bx, by, bz = math.sin(t), sl * math.cos(t), -cl * math.cos(t)
        # Chordwise right-of-blade vector (leading edge -> trailing edge for CCW rotation from above):
        wx, wy, wz = math.cos(t), -sl * math.sin(t), cl * math.sin(t)
        # Rotor axis normal: (0, cl, sl)
        return (
            mast_x + r * bx + w * wx,
            hub_y + r * by + w * wy + h_off * cl,
            mast_z + r * bz + w * wz + h_off * sl,
        )

    for i in range(4):
        # Heavy root strap pack & forked blade retention cuff (r = 0.30 .. 1.18 m)
        bm_rotor.strut(rotor_pt(i, 0.28, 0.0, 0.0), rotor_pt(i, 0.88, 0.0, 0.0), 0.19, 0.13, 0.17, 0.11,
                       recipe=GUNMETAL, bevel=0.012)
        # Blade root grip clevis + twin vertical retention pins & bolts (r = 0.88 .. 1.24 m)
        bm_rotor.strut(rotor_pt(i, 0.86, 0.0, 0.0), rotor_pt(i, 1.24, 0.0, 0.0), 0.26, 0.12, 0.24, 0.095,
                       recipe=STEEL_DARK, bevel=0.010)
        for pr in (0.98, 1.14):
            bm_rotor.tube([rotor_pt(i, pr, 0.0, -0.08), rotor_pt(i, pr, 0.0, 0.085)], 0.024, BARE_METAL, sides=6)

        # Pitch horn arm projecting from cuff + articulated vertical pitch control link down to swashplate!
        horn_tip = rotor_pt(i, 0.56, 0.19, -0.01)
        bm_rotor.strut(rotor_pt(i, 0.58, 0.05, 0.0), horn_tip, 0.045, 0.042, recipe=STEEL_DARK, bevel=0.0)
        swash_pt = rotor_pt(i, 0.27, 0.17, -0.18)
        bm_rotor.tube([swash_pt, horn_tip], 0.016, BARE_METAL, sides=6)

        # Elastomeric lead-lag damper cylinder bridging blade cuff to hub lag lug!
        d_hub = rotor_pt(i, 0.34, -0.22, 0.02)
        d_cuff = rotor_pt(i, 0.84, -0.14, 0.01)
        bm_rotor.tube([d_hub, d_cuff], 0.034, OLIVE_DARK, sides=6)
        bm_rotor.tube([rotor_pt(i, 0.72, -0.16, 0.01), d_cuff], 0.020, CHROME_ROD, sides=6)

    rotor_obj = bm_rotor.finish(
        glb_node="rotor",
        origin_body=hub_pivot,
        extras={"axis": [0.0, -1.0, 0.0], "min_deg": 0.0, "max_deg": 360.0},
    )

    # =========================================================================
    # 3. `blade_1..blade_4` — AIRFOIL, 8 DEG TWIST, 0.50 M STATIC DROOP, SWEPT TIP, PALE LEADING EDGE
    #    Children of `rotor`, pivots at r = 0.38 m (exact existing offsets!)
    # =========================================================================
    blade_prof = airfoil_ring_2d(n_side=6, thick=0.115, camber=0.022)
    blade_objs: list[bpy.types.Object] = []

    for i in range(4):
        b_pivot = rotor_pt(i, 0.38, 0.0, 0.0)
        bm_b = GunshipMesh(f"blade_{i + 1}", lod=lod, collection=collection)
        t = i * math.pi * 0.5
        bx, by, bz = math.sin(t), sl * math.cos(t), -cl * math.cos(t)
        lx, ly, lz = math.cos(t), -sl * math.sin(t), cl * math.sin(t)  # leading-edge direction
        nx_r, ny_r, nz_r = 0.0, cl, sl

        r_stations = [1.08, 1.34, 2.50, 4.00, 5.50, 6.66, 7.3152]
        # Split airfoil ring into leading-edge pale erosion strip (front 20% chord) and dark olive-charcoal main blade!
        main_rings = []
        le_rings = []
        for r in r_stations:
            u_span = (r - 1.08) / (7.3152 - 1.08)
            droop = -0.50 * (u_span ** 2.1)
            chord = 0.36 if r < 1.25 else (0.533 if r <= 6.66 else lerp(0.533, 0.38, (r - 6.66) / (7.3152 - 6.66)))
            sweep_aft = 0.0 if r <= 6.66 else (r - 6.66) * math.tan(math.radians(20.0))
            twist = math.radians(lerp(10.0, 2.0, u_span))
            ct, st_a = math.cos(twist), math.sin(twist)

            ring_main = []
            for u, yt in blade_prof:
                # u=0 is LE (+0.28*chord along +L), u=1 is TE (-0.72*chord along +L)
                dc_l = (0.28 - u) * chord - sweep_aft
                dy_l = yt * chord
                # Positive pitch lifts LE (+dc_l -> +up)
                dc_r = dc_l * ct - dy_l * st_a
                dy_r = dc_l * st_a + dy_l * ct
                ring_main.append((
                    mast_x + r * bx + dc_r * lx + (droop + dy_r) * nx_r,
                    hub_y + r * by + dc_r * ly + (droop + dy_r) * ny_r,
                    mast_z + r * bz + dc_r * lz + (droop + dy_r) * nz_r,
                ))
            main_rings.append(ring_main)

            # Pale titanium leading-edge erosion sheath wrapping the front 18% chord (slightly 1.5 mm proud)
            if r >= 1.30:
                le_pts = []
                for u_le, sgn_y in ((0.18, -1.0), (0.04, -1.0), (0.0, 0.0), (0.04, 1.0), (0.18, 1.0)):
                    yu, yl = (0.0, 0.0) if u_le == 0.0 else (0.062 * math.sqrt(u_le) * 2.2, -0.048 * math.sqrt(u_le) * 2.2)
                    dy_l = (yu if sgn_y >= 0 else yl) * chord + (0.0022 * sgn_y)
                    dc_l = (0.28 - u_le) * chord + (0.0025 if u_le < 0.03 else 0.0) - sweep_aft
                    dc_r = dc_l * ct - dy_l * st_a
                    dy_r = dc_l * st_a + dy_l * ct
                    le_pts.append((
                        mast_x + r * bx + dc_r * lx + (droop + dy_r) * nx_r,
                        hub_y + r * by + dc_r * ly + (droop + dy_r) * ny_r,
                        mast_z + r * bz + dc_r * lz + (droop + dy_r) * nz_r,
                    ))
                le_rings.append(le_pts)

        bm_b.loft_rings(main_rings, BLADE_DARK, closed_ring=True, cap0=True, cap1=True, smooth=True)
        bm_b.loft_rings(le_rings, BLADE_EDGE, closed_ring=False, cap0=False, cap1=False, smooth=True, recalc=False)
        # Root cuff transition fairing joining hub cuff (r=1.08) smoothly into blade airfoil
        bm_b.strut(rotor_pt(i, 0.96, 0.0, 0.0), rotor_pt(i, 1.24, 0.0, -0.004), 0.22, 0.085, 0.30, 0.062,
                   recipe=GUNMETAL, bevel=0.008)

        blade_objs.append(bm_b.finish(glb_node=f"blade_{i + 1}", origin_body=b_pivot, parent=rotor_obj))

    return [mast_obj, rotor_obj, *blade_objs]


def build_optics_and_gun(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Build articulated nose `optics` (lower twin-window drum + upper smaller FLIR turret on collar)
    and chin autocannon `mount` (cradle yoke, recoil springs, belt chute, receiver, slotted muzzle)."""

    # =========================================================================
    # 1. `optics` — ARTICULATED DUAL-TURRET NOSE SIGHT (pivot (0, -0.32, 4.52))
    # =========================================================================
    op_pivot = (0.0, -0.32, 4.52)
    bm_op = GunshipMesh("optics", lod=lod, collection=collection)

    # Azimuth turntable collar & twin-cheek gimbal mounting shroud
    bm_op.revolved([(0.34, -0.05), (0.36, 0.02), (0.35, 0.12), (0.30, 0.18)],
                   (0.0, -0.38, 4.50), (0.0, 0.0, 1.0), OLIVE_DARK, sides=12, smooth=True, cap0=True, cap1=True)
    # Lower target-acquisition drum housing (sleek faceted twin-window turret tucked tight to collar!)
    bm_op.box((0.0, -0.44, 4.82), (0.68, 0.39, 0.50), OLIVE_SKIN, bevel=0.068, segs=1)
    # Side elevation gimbal trunnions & reinforcement ribs on lower drum
    for s in (-1.0, 1.0):
        bm_op.revolved([(0.12, 0.0), (0.12, 0.045), (0.09, 0.06)],
                       (s * 0.33, -0.44, 4.82), (s, 0.0, 0.0), GUNMETAL, sides=8, smooth=True, cap1=True)
    # Left window: wide rectangular FLIR / thermal imager aperture with deep hood & dark glossy optical glass
    bm_op.box((-0.155, -0.44, 5.08), (0.27, 0.27, 0.10), GUNMETAL, bevel=0.016, segs=1)
    bm_op.box((-0.155, -0.44, 5.12), (0.22, 0.22, 0.03), EXHAUST_CAVITY, bevel=0.0, segs=1)
    bm_op.quad([(-0.25, -0.535, 5.138), (-0.06, -0.535, 5.138), (-0.06, -0.345, 5.138), (-0.25, -0.345, 5.138)],
               VISOR_GLASS, smooth=False, out_dir=(0.0, 0.0, 1.0))
    # Right window: circular daylight / laser optics barrel with stepped shroud & dark coated lens
    bm_op.revolved([(0.135, 5.02), (0.138, 5.12), (0.122, 5.14), (0.112, 5.10)],
                   (0.17, -0.44, 0.0), (0.0, 0.0, 1.0), GUNMETAL, sides=12, smooth=True)
    bm_op.revolved([(0.005, 5.115), (0.110, 5.115)],
                   (0.17, -0.44, 0.0), (0.0, 0.0, 1.0), VISOR_GLASS, sides=12, smooth=False)
    # Small laser rangefinder port beside right lens
    bm_op.revolved([(0.036, 5.04), (0.036, 5.12), (0.028, 5.12)],
                   (0.015, -0.37, 0.0), (0.0, 0.0, 1.0), STEEL_DARK, sides=8, smooth=True)

    # Upper smaller pilot night-vision turret on twin-arm yoke fork (tucked snugly above lower drum!)
    bm_op.box((0.0, -0.21, 4.72), (0.38, 0.14, 0.24), OLIVE_DARK, bevel=0.022, segs=1)
    for s in (-1.0, 1.0):
        bm_op.strut((s * 0.19, -0.19, 4.72), (s * 0.19, -0.02, 4.75), 0.048, 0.085, recipe=GUNMETAL, bevel=0.0)
    # Upper cylindrical-spherical turret ball + recessed circular dark infrared window
    bm_op.revolved([(0.145, -0.13), (0.178, -0.07), (0.178, 0.07), (0.145, 0.13)],
                   (0.0, -0.02, 4.75), (1.0, 0.0, 0.0), OLIVE_DARK, sides=12, smooth=True, cap0=True, cap1=True)
    bm_op.revolved([(0.122, 4.86), (0.125, 4.96), (0.110, 4.98), (0.100, 4.94)],
                   (0.0, -0.02, 0.0), (0.0, 0.0, 1.0), GUNMETAL, sides=12, smooth=True)
    bm_op.revolved([(0.005, 4.955), (0.100, 4.955)],
                   (0.0, -0.02, 0.0), (0.0, 0.0, 1.0), VISOR_GLASS, sides=12, smooth=False)

    op_obj = bm_op.finish(glb_node="optics", origin_body=op_pivot)

    # =========================================================================
    # 2. `mount` — CHIN 30 MM AUTOCANNON ON CRADLE (pivot (0, -0.92, 2.82))
    #    Yoke cradle, dual recoil spring cylinders, receiver, belt chute, slotted muzzle!
    # =========================================================================
    gn_pivot = (0.0, -0.92, 2.82)
    bm_gn = GunshipMesh("mount", lod=lod, collection=collection)

    # Upper azimuth turret ring & heavy twin-arm trunnion cradle under front seat
    bm_gn.revolved([(0.28, -0.92), (0.29, -0.98), (0.25, -1.04)],
                   (0.0, 0.0, 2.82), (0.0, 1.0, 0.0), OLIVE_DARK, sides=16, smooth=True, cap0=True, cap1=True)
    for s in (-1.0, 1.0):
        bm_gn.strut((s * 0.21, -0.98, 2.80), (s * 0.19, -1.32, 2.82), 0.068, 0.16, 0.055, 0.13,
                    recipe=OLIVE_DARK, bevel=0.008)
        bm_gn.revolved([(0.055, 0.0), (0.055, 0.04)],
                       (s * 0.19, -1.32, 2.82), (s, 0.0, 0.0), STEEL_DARK, sides=10, smooth=True, cap1=True)

    # Main receiver housing block + electric drive motor cylinder + ejection port
    bm_gn.box((0.0, -1.32, 2.82), (0.22, 0.22, 0.88), GUNMETAL, bevel=0.016, segs=1)
    bm_gn.box((0.0, -1.24, 3.06), (0.16, 0.12, 0.34), STEEL_DARK, bevel=0.008, segs=1)

    # Dual external recoil buffer / spring cylinders flanking the barrel collar!
    for s in (-1.0, 1.0):
        bm_gn.revolved([(0.036, 2.86), (0.036, 3.44), (0.022, 3.46), (0.022, 3.62)],
                       (s * 0.115, -1.32, 0.0), (0.0, 0.0, 1.0), STEEL_DARK, sides=8, smooth=True, cap0=True, cap1=True)
        # Coiled recoil spring rings along exposed forward rod
        for kz in range(4):
            rz = 3.47 + kz * 0.034
            bm_gn.revolved([(0.032, rz - 0.007), (0.032, rz + 0.007)],
                           (s * 0.115, -1.32, 0.0), (0.0, 0.0, 1.0), BARE_METAL, sides=6, smooth=False)

    # Flexible armoured ammunition belt feed chute curving from belly magazine into left-aft receiver!
    chute_path = [
        (-0.08, -0.96, 2.34),
        (-0.14, -1.10, 2.42),
        (-0.16, -1.24, 2.54),
        (-0.12, -1.32, 2.66),
    ]
    bm_gn.tube(chute_path, 0.048, STEEL_DARK, sides=6, oval=(1.35, 0.65))

    # Heavy tapered cannon barrel + cooling sleeve + slotted flash suppressor / muzzle brake!
    bm_gn.revolved(
        [(0.068, 3.22), (0.062, 3.62), (0.042, 3.66), (0.036, 4.62), (0.044, 4.66)],
        (0.0, -1.32, 0.0), (0.0, 0.0, 1.0), GUNMETAL, sides=10, smooth=True, cap0=True, cap1=True,
    )
    # Slotted muzzle brake: inner dark bore + 4 fluted radial bridge bars + front retaining ring!
    bm_gn.revolved([(0.030, 4.64), (0.030, 4.86), (0.020, 4.86), (0.020, 4.64)],
                   (0.0, -1.32, 0.0), (0.0, 0.0, 1.0), EXHAUST_CAVITY, sides=8, smooth=False)
    bm_gn.revolved([(0.056, 4.64), (0.056, 4.70)], (0.0, -1.32, 0.0), (0.0, 0.0, 1.0), STEEL_DARK, sides=8, smooth=True)
    bm_gn.revolved([(0.056, 4.84), (0.056, 4.90)], (0.0, -1.32, 0.0), (0.0, 0.0, 1.0), STEEL_DARK, sides=8, smooth=True)
    for k in range(4):
        a = k * math.pi * 0.5 + math.pi * 0.25
        bm_gn.strut(
            (0.046 * math.cos(a), -1.32 + 0.046 * math.sin(a), 4.66),
            (0.046 * math.cos(a), -1.32 + 0.046 * math.sin(a), 4.88),
            0.016, 0.016, recipe=STEEL_DARK, bevel=0.002,
        )

    gn_obj = bm_gn.finish(glb_node="mount", origin_body=gn_pivot)
    return [op_obj, gn_obj]


def _build_aircraft_wheel(
    name: str,
    hub_body: tuple[float, float, float],
    side: int,
    radius: float,
    width: float,
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> bpy.types.Object:
    """Aircraft tyre with circumferential tread grooves & shoulder lugs, bolted split rim & brake disc."""
    bm = GunshipMesh(name, lod=lod, collection=collection)
    cx, cy, cz = hub_body
    hw = width * 0.5
    rim_r = radius * 0.54
    sides = 10 if lod == "full" else 8

    # Grooved aircraft tyre profile (closed loop with 2 crisp circumferential drainage grooves!)
    tyre_prof = [
        (rim_r - 0.008, -hw * 0.80),
        (radius * 0.80, -hw * 0.98),
        (radius - 0.004, -hw * 0.68),
        (radius - 0.002, -hw * 0.28),
        (radius - 0.015, -hw * 0.20),  # groove 1
        (radius - 0.002, -hw * 0.12),
        (radius - 0.002,  hw * 0.12),
        (radius - 0.015,  hw * 0.20),  # groove 2
        (radius - 0.002,  hw * 0.28),
        (radius - 0.004,  hw * 0.68),
        (radius * 0.80,  hw * 0.98),
        (rim_r - 0.008,  hw * 0.80),
    ]
    bm.revolved(tyre_prof, (cx, cy, cz), (1.0, 0.0, 0.0), TYRE_MAT, sides=sides, smooth=True, closed_profile=True)

    # Split-rim aircraft wheel hub (dished olive/steel rim + raised bolt ring + center axle cap!)
    rim_prof = [
        (rim_r + 0.006, -hw * 0.82),
        (rim_r - 0.018, -hw * 0.86),
        (rim_r * 0.48,  -hw * 0.68),
        (0.010,         -hw * 0.88),
        (0.010,          hw * 0.88),
        (rim_r * 0.48,   hw * 0.68),
        (rim_r - 0.018,  hw * 0.86),
        (rim_r + 0.006,  hw * 0.82),
    ]
    bm.revolved(rim_prof, (cx, cy, cz), (1.0, 0.0, 0.0), OLIVE_DARK, sides=sides, smooth=True, closed_profile=True)
    # Axle nut & raised bolt-circle flange on outboard face
    out_s = float(side) if side != 0 else 1.0
    bm.revolved([(rim_r * 0.26, hw * 0.84 * out_s), (rim_r * 0.22, hw * 1.02 * out_s)],
                (cx, cy, cz), (1.0, 0.0, 0.0), BARE_METAL, sides=6, smooth=False, cap1=True)
    bm.revolved([(rim_r * 0.78, hw * 0.74 * out_s), (rim_r * 0.66, hw * 0.78 * out_s)],
                (cx, cy, cz), (1.0, 0.0, 0.0), BARE_METAL, sides=sides, smooth=False)

    # Inboard steel disc brake rotor & hydraulic brake caliper (on main wheels)
    if side != 0:
        in_x = cx - out_s * (hw * 0.78)
        bm.revolved([(rim_r * 0.45, -0.012), (rim_r * 0.88, -0.012), (rim_r * 0.88, 0.012), (rim_r * 0.45, 0.012)],
                    (in_x, cy, cz), (1.0, 0.0, 0.0), BARE_METAL, sides=10, smooth=False, closed_profile=True)
        bm.box((in_x - out_s * 0.025, cy + rim_r * 0.56, cz - rim_r * 0.22),
               (0.065, 0.14, 0.12), GUNMETAL, bevel=0.008, segs=1)

    return bm.finish(glb_node=name, origin_body=hub_body)


def build_landing_gear(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Build trailing-arm main landing gear (`leg_main_l/r`, `wheel_main_l/r`) and
    castering tail landing gear (`leg_tail`, `wheel_tail`) at exact physics pivots."""
    objs: list[bpy.types.Object] = []

    # ---- Main Landing Gear (left s=-1, right s=+1) ----
    for s, suffix in ((-1, "main_l"), (1, "main_r")):
        leg_piv = (1.351 * s, -0.55, 1.485)
        whl_piv = (1.351 * s, -1.611, 1.485)
        bm_leg = GunshipMesh(f"leg_{suffix}", lod=lod, collection=collection)

        # Heavy trailing-arm main strut box beam curving from fuselage mount out & down to axle!
        p_root = (0.76 * s, -0.78, 1.88)
        p_knee = (1.16 * s, -1.26, 1.62)
        p_axle = (1.23 * s, -1.611, 1.485)
        bm_leg.strut(p_root, p_knee, 0.11, 0.14, 0.095, 0.115, recipe=OLIVE_SKIN, bevel=0.012)
        bm_leg.strut(p_knee, p_axle, 0.095, 0.115, 0.085, 0.095, recipe=OLIVE_DARK, bevel=0.010)
        # Axle spindle extending into wheel hub
        bm_leg.tube([p_axle, (1.351 * s, -1.611, 1.485)], 0.048, STEEL_DARK, sides=10)

        # Upper hydraulic shock-absorber oleo cylinder + bright chrome piston rod!
        sh_top = (0.82 * s, -0.55, 1.46)
        sh_mid = (1.06 * s, -1.04, 1.54)
        sh_bot = (1.20 * s, -1.42, 1.52)
        bm_leg.tube([sh_top, sh_mid], [0.068, 0.062], OLIVE_DARK, sides=10)
        bm_leg.tube([sh_mid, sh_bot], 0.036, CHROME_ROD, sides=10)
        # Torque scissors (2 hinged links behind shock strut)
        sc_mid = (1.08 * s, -1.22, 1.38)
        bm_leg.strut(sh_mid, sc_mid, 0.022, 0.028, recipe=STEEL_DARK, bevel=0.003)
        bm_leg.strut(sc_mid, sh_bot, 0.022, 0.028, recipe=STEEL_DARK, bevel=0.003)

        # Aft diagonal drag link brace from fuselage aft bulkhead to axle knee
        bm_leg.tube([(0.78 * s, -0.78, 0.96), (1.18 * s, -1.46, 1.44)], [0.042, 0.034], OLIVE_SKIN, sides=8)
        # Hydraulic brake line running along strut
        bm_leg.tube([(0.80 * s, -0.76, 1.80), (1.14 * s, -1.25, 1.56), (1.22 * s, -1.55, 1.44)],
                    0.009, RUBBER_DARK, sides=6)

        objs.append(bm_leg.finish(glb_node=f"leg_{suffix}", origin_body=leg_piv))
        objs.append(_build_aircraft_wheel(f"wheel_{suffix}", whl_piv, s, radius=0.32, width=0.224,
                                          lod=lod, collection=collection))

    # ---- Tail Landing Gear (`leg_tail`, `wheel_tail`) ----
    t_leg_piv = (0.0, -0.36, -7.334)
    t_whl_piv = (0.0, -1.72, -7.334)
    bm_tl = GunshipMesh("leg_tail", lod=lod, collection=collection)
    # Upper fairing mount + vertical oleo cylinder + chrome shaft
    bm_tl.box((0.0, -0.44, -7.12), (0.18, 0.22, 0.42), OLIVE_DARK, bevel=0.014, segs=1)
    bm_tl.tube([(0.0, -0.38, -7.10), (0.0, -1.16, -7.14)], [0.078, 0.068], OLIVE_SKIN, sides=10)
    bm_tl.tube([(0.0, -1.14, -7.14), (0.0, -1.42, -7.15)], 0.042, CHROME_ROD, sides=10)
    # Castering trailing fork straddling the tail wheel + torque link + aft diagonal drag brace!
    bm_tl.box((0.0, -1.43, -7.16), (0.14, 0.08, 0.14), GUNMETAL, bevel=0.008, segs=1)
    for s in (-1.0, 1.0):
        bm_tl.strut((s * 0.06, -1.44, -7.15), (s * 0.105, -1.72, -7.334), 0.036, 0.052, 0.028, 0.040,
                    recipe=OLIVE_DARK, bevel=0.005)
    bm_tl.tube([(-0.11, -1.72, -7.334), (0.11, -1.72, -7.334)], 0.024, STEEL_DARK, sides=8)
    bm_tl.tube([(0.0, -0.36, -7.72), (0.0, -1.12, -7.16)], 0.032, STEEL_DARK, sides=8)
    objs.append(bm_tl.finish(glb_node="leg_tail", origin_body=t_leg_piv))
    objs.append(_build_aircraft_wheel("wheel_tail", t_whl_piv, 0, radius=0.19, width=0.136,
                                      lod=lod, collection=collection))

    return objs
