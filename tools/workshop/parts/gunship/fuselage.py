"""Main narrow flat-slab fuselage, stepped tandem cockpit, cheek avionics fairings,
crew interior & articulated helmets, doors/hinges, cable cutters, steps, handles, and antennas.
"""

from __future__ import annotations

import math
import bpy
from mathutils import Vector

from .surface import (
    ANTIGLARE,
    BARE_METAL,
    CANOPY_GLASS,
    COAMING,
    CREW_HELMET,
    CREW_SUIT,
    EXHAUST_CAVITY,
    FRAME_OLIVE,
    GUNMETAL,
    OLIVE_DARK,
    OLIVE_SKIN,
    RUBBER_DARK,
    SEAL_BLK,
    SEAT_DARK,
    STEEL_DARK,
    VISOR_GLASS,
    WEBBING,
    GunshipMesh,
    lerp,
    slab_fuselage_section,
)


def _add_ellipsoid(bm: GunshipMesh, center: tuple[float, float, float], rx: float, ry: float, rz: float,
                   recipe: str, segs: int = 12, rings: int = 7) -> None:
    cx, cy, cz = center
    ring_pts: list[list[tuple[float, float, float]]] = []
    for ir in range(1, rings):
        phi = -math.pi * 0.5 + math.pi * ir / rings
        cp, sp = math.cos(phi), math.sin(phi)
        row = []
        for k in range(segs):
            th = 2.0 * math.pi * k / segs
            row.append((cx + rx * cp * math.cos(th), cy + ry * sp, cz + rz * cp * math.sin(th)))
        ring_pts.append(row)
    bm.loft_rings(ring_pts, recipe, closed_ring=True, cap0=True, cap1=True, smooth=True)


def build_fuselage_and_cockpit(
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Build narrow angular fuselage, cheek fairings, stepped cockpit with glass thickness & seals,
    doors/hinges, steps/handles/cutters/antennas, interior seats/crew torsos, and articulated helmets."""
    bm = GunshipMesh("body_fuselage", lod=lod, collection=collection)
    bm_glass = GunshipMesh("body_glass", lod=lod, collection=collection)

    # =========================================================================
    # 1. NARROW ANGULAR FLAT-SLAB FUSELAGE HULL (nose collar Z=+4.42 -> tail transition Z=-2.75)
    #    Clear flat belly keel line, crisp lower chine, flat tumbled slab flanks!
    # =========================================================================
    # (z, hw_bot, hw_mid, hw_top, y_keel, y_chine, y_shoulder, y_top, keel_flat)
    hull_stations = [
        ( 4.44, 0.34, 0.42, 0.34, -0.78, -0.68, -0.26, -0.18, 0.16),  # nose collar join
        ( 4.28, 0.42, 0.50, 0.44, -0.90, -0.78, -0.22, -0.17, 0.22),  # front anti-glare edge
        ( 3.60, 0.48, 0.56, 0.54, -0.96, -0.84, -0.22, -0.20, 0.28),  # front cockpit lower tub
        ( 2.55, 0.52, 0.59, 0.58, -0.98, -0.86, -0.20, -0.20, 0.32),  # inter-cockpit step
        ( 1.45, 0.56, 0.62, 0.60, -0.98, -0.86, -0.18, -0.20, 0.34),  # rear cockpit / main gear bulkhd
        ( 0.56, 0.58, 0.65, 0.62, -0.98, -0.85,  0.22,  0.74, 0.34),  # aft cockpit bulkhead rises!
        ( 0.18, 0.60, 0.67, 0.60, -0.96, -0.82,  0.76,  1.06, 0.34),  # transmission deck front
        (-0.85, 0.58, 0.66, 0.58, -0.90, -0.74,  0.78,  1.05, 0.32),  # mid transmission / wing carrythrough
        (-1.65, 0.50, 0.58, 0.48, -0.76, -0.62,  0.66,  0.88, 0.26),  # aft engine bay taper
        (-2.55, 0.36, 0.42, 0.33, -0.56, -0.44,  0.34,  0.48, 0.18),  # seamless transition into tail boom
    ]
    hull_rings = [slab_fuselage_section(*st) for st in hull_stations]
    # Smoothly blended loft with crisp horizontal chines
    bm.loft_rings(hull_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=False, smooth=False)

    # Raised aft transmission / avionics upper turtledeck fairing (sculpted angular shroud around rotor mast)
    deck_stations = [
        ( 0.74, 0.44, 0.48, 0.42, 0.68, 0.72, 1.06, 1.18, 0.24),
        ( 0.37, 0.50, 0.54, 0.42, 0.72, 0.76, 1.06, 1.18, 0.26),
        (-0.45, 0.50, 0.54, 0.42, 0.72, 0.76, 1.02, 1.16, 0.26),
        (-1.25, 0.44, 0.48, 0.36, 0.66, 0.70, 0.90, 1.02, 0.22),
        (-2.10, 0.32, 0.35, 0.24, 0.48, 0.52, 0.66, 0.76, 0.14),
        (-2.62, 0.22, 0.24, 0.16, 0.28, 0.32, 0.44, 0.50, 0.08),
    ]
    bm.loft_rings([slab_fuselage_section(*st) for st in deck_stations], OLIVE_SKIN,
                  closed_ring=True, cap0=True, cap1=True, smooth=False)

    # Mist-coloured anti-glare deck ahead of the front windscreen (flat trapezoidal top nose brow)
    ag_pts = [
        [(-0.34, -0.175, 4.42), (0.34, -0.175, 4.42)],
        [(-0.43, -0.165, 4.26), (0.43, -0.165, 4.26)],
        [(-0.48, -0.170, 4.02), (0.48, -0.170, 4.02)],
    ]
    bm.grid(ag_pts, ANTIGLARE, smooth=False, out_dir=(0.0, 1.0, 0.2))
    # Anti-glare raised forward lip / wiper fairing strip
    bm.box((0.0, -0.160, 4.26), (0.82, 0.024, 0.06), ANTIGLARE, bevel=0.004, segs=1)

    # Nose collar ring where the articulated optics turret attaches (Z = +4.42..+4.52)
    bm.revolved(
        [(0.34, -0.04), (0.38, 0.0), (0.38, 0.07), (0.33, 0.10), (0.28, 0.10)],
        (0.0, -0.36, 4.42), (0.0, 0.0, 1.0), OLIVE_DARK, sides=16, smooth=True, cap0=False, cap1=True,
    )

    # =========================================================================
    # 2. LONG FLAT-SLAB CHEEK AVIONICS FAIRINGS (EFABs) — nose to wing, louvers & hatches
    # =========================================================================
    for s in (-1.0, 1.0):
        # Angular trapezoidal sponson running from Z=+4.05 back to Z=-1.55 (tucking cleanly under wing!)
        # (z, x_in, x_out_bot, x_out_top, y_bot, y_mid, y_top)
        cheek_st = [
            ( 4.06, 0.44, 0.50, 0.48, -0.82, -0.60, -0.44),
            ( 3.72, 0.48, 0.80, 0.74, -0.86, -0.60, -0.32),
            ( 2.85, 0.52, 0.96, 0.88, -0.88, -0.58, -0.24),
            ( 1.65, 0.56, 1.01, 0.92, -0.88, -0.56, -0.22),
            ( 0.45, 0.58, 1.01, 0.92, -0.86, -0.54, -0.22),
            (-0.75, 0.56, 0.94, 0.86, -0.80, -0.50, -0.22),
            (-1.55, 0.48, 0.72, 0.66, -0.68, -0.44, -0.24),
            (-2.15, 0.38, 0.46, 0.42, -0.56, -0.38, -0.26),
        ]
        c_rings = []
        for z, xin, xob, xot, yb, ym, yt in cheek_st:
            # Crisp 6-point flat-slab cross-section with bevelled upper & lower edges
            r = [
                (s * xin, yb, z),
                (s * (xob - 0.05), yb, z),
                (s * xob, yb + 0.06, z),
                (s * xob, ym + 0.14, z),
                (s * xot, yt - 0.04, z),
                (s * (xot - 0.06), yt, z),
                (s * xin, yt, z),
            ]
            if s < 0:
                r = list(reversed(r))
            c_rings.append(r)
        bm.loft_rings(c_rings, OLIVE_SKIN, closed_ring=True, cap0=True, cap1=True, smooth=False)

        # Raised avionics access hatches with 2-3 mm dark gaps & hinge barrels along cheek flanks
        for hz, hw, hh in ((3.18, 0.68, 0.38), (2.22, 0.78, 0.42), (0.98, 0.76, 0.42)):
            bm.raised_hatch(
                (s * 0.995, -0.54, hz), (s, 0.0, 0.0), (0.0, 0.0, 1.0),
                hw, hh, depth=0.009, gap=0.003, recipe=OLIVE_SKIN, hinges=2,
            )
        # Recessed cooling louver banks on forward & aft cheek bays
        bm.louver_bank((s * 0.96, -0.52, 3.62), (s, 0.0, 0.18), (0.0, 0.0, 1.0), 0.24, 0.22, count=6)
        bm.louver_bank((s * 0.95, -0.50, -0.22), (s, 0.0, -0.05), (0.0, 0.0, 1.0), 0.34, 0.24, count=7)
        # Upper cheek anti-skid walkway strip & maintenance fastener bar
        bm.box((s * 0.76, -0.214, 1.75), (0.24, 0.012, 2.35), RUBBER_DARK, bevel=0.003, segs=1)

        # External crew boarding steps (under front & rear cockpit doors) + recessed step pockets
        for sz in (1.36, 2.94):
            # Angled tubular foot stirrup with knurled bare-metal worn tread bar!
            bm.tube([(s * 0.76, -0.82, sz - 0.18), (s * 1.02, -1.04, sz - 0.16)], 0.016, STEEL_DARK, sides=6)
            bm.tube([(s * 0.76, -0.82, sz + 0.18), (s * 1.02, -1.04, sz + 0.16)], 0.016, STEEL_DARK, sides=6)
            bm.box((s * 1.02, -1.04, sz), (0.055, 0.022, 0.34), BARE_METAL, bevel=0.004, segs=1)
        # Recessed crew handholds / grab handles on fuselage flanks below canopy sill
        for gz, gy in ((2.60, -0.26), (1.05, -0.24), (-0.15, 0.05)):
            bm.tube([(s * 0.62, gy, gz - 0.09), (s * 0.68, gy, gz - 0.08),
                     (s * 0.68, gy, gz + 0.08), (s * 0.62, gy, gz + 0.09)], 0.010, BARE_METAL, sides=6)

        # Forward air-data / pitot sensor boom & yaw vane on nose cheek
        bm.tube([(s * 0.74, -0.44, 3.85), (s * 0.88, -0.44, 3.92), (s * 0.88, -0.44, 4.24)], 0.011, STEEL_DARK, sides=6)
        bm.tube([(s * 0.88, -0.44, 4.22), (s * 0.88, -0.44, 4.38)], 0.006, BARE_METAL, sides=6)

    # Belly keel panels, armor skid plate, drain vents, and lower gun-bay surround
    bm.box((0.0, -0.985, 1.45), (0.58, 0.024, 3.10), OLIVE_DARK, bevel=0.006, segs=1)
    # Sleek ventral wire/cable cutter below nose behind chin gun
    bm.strut((0.0, -0.96, 2.24), (0.0, -1.19, 2.02), 0.016, 0.055, 0.012, 0.028, recipe=STEEL_DARK, bevel=0.002)
    bm.strut((0.0, -0.96, 2.18), (0.0, -1.19, 2.02), 0.008, 0.024, 0.006, 0.016, recipe=BARE_METAL, bevel=0.001)
    bm.strut((0.0, -0.96, 1.94), (0.0, -1.19, 2.02), 0.014, 0.030, 0.010, 0.022, recipe=STEEL_DARK, bevel=0.002)
    # Ventral UHF/transponder blade antennas under mid-belly
    for az, ah in ((0.45, 0.22), (-1.15, 0.18)):
        bm.box((0.0, -0.98 - ah * 0.5, az), (0.014, ah, 0.12), RUBBER_DARK, bevel=0.003, segs=1, rot_body=(math.radians(-18.0), 0.0, 0.0))

    # =========================================================================
    # 3. STEPPED TANDEM COCKPIT: FLAT GLASS PANES WITH THICKNESS, SEALS,
    #    THIN CHAMFERED FRAMES, CREW DOORS & HINGES
    # =========================================================================
    # Canopy roof spine stations: (z, half_width_top, y_top, half_width_sill, y_sill)
    # Exact match to gunship_cockpit.py eye heights: front eye (0, 0.37, 2.98), rear eye (0, 0.79, 1.47)!
    canopy_st = [
        (4.28, 0.38, -0.15, 0.48, -0.17),   # 0: front windscreen base
        (3.40, 0.44,  0.74, 0.58, -0.20),   # 1: front windscreen top brow
        (2.52, 0.45,  0.76, 0.59, -0.20),   # 2: inter-cockpit step bottom
        (1.94, 0.45,  1.20, 0.60, -0.18),   # 3: rear windscreen top brow
        (0.76, 0.44,  1.18, 0.61, -0.16),   # 4: rear canopy roof aft edge
        (0.46, 0.42,  0.72, 0.61,  0.18),   # 5: rear bulkhead fairing join
    ]

    def add_framed_pane(
        p00: tuple[float, float, float],
        p10: tuple[float, float, float],
        p11: tuple[float, float, float],
        p01: tuple[float, float, float],
        out_dir: tuple[float, float, float],
        frame_w: float = 0.032,
        glass_thick: float = 0.016,
        is_door: bool = False,
    ) -> None:
        """Build one flat bulletproof glass pane with thin chamfered outer frame, black rubber seal,
        and 16 mm dark laminated edge depth inside the frame!"""
        pts = [Vector(p00), Vector(p10), Vector(p11), Vector(p01)]
        e0 = pts[1] - pts[0]
        e1 = pts[3] - pts[0]
        n = e0.cross(e1).normalized()
        if n.dot(Vector(out_dir)) < 0.0:
            n = -n
            pts = [pts[0], pts[3], pts[2], pts[1]]
        ctr = sum(pts, Vector((0, 0, 0))) * 0.25

        def inset_pt(p: Vector, amount: float, n_off: float = 0.0) -> tuple[float, float, float]:
            to_c = (ctr - p)
            L = to_c.length
            return tuple(p + to_c * (amount / max(L, 1e-4)) + n * n_off)

        # 1. Outer structural frame bars
        for i in range(4):
            a, b = pts[i], pts[(i + 1) % 4]
            bm.strut(tuple(a), tuple(b), frame_w, frame_w * 0.92, recipe=FRAME_OLIVE, bevel=0.0)
        # 2. Inner black EPDM rubber weatherstrip seal & 16 mm laminated glass reveal inside frame!
        g_out = [inset_pt(p, frame_w * 0.58, 0.002) for p in pts]
        g_in = [inset_pt(p, frame_w * 0.72, -0.002 - glass_thick) for p in pts]
        bm.loft_rings([g_out, g_in], SEAL_BLK, closed_ring=True, cap0=False, cap1=False, smooth=False, recalc=False)
        # 3. Flat outer glass pane (`canopy_glass`)
        bm_glass.quad([inset_pt(p, frame_w * 0.68, -0.002) for p in pts], CANOPY_GLASS, smooth=False, out_dir=tuple(n))

        # 5. If this is a crew entry door pane, add recessed door edge gap, external barrel hinges & flush latch!
        if is_door:
            # Door shut outline slightly inset from frame perimeter
            for i in range(4):
                a = inset_pt(pts[i], 0.004, 0.015)
                b = inset_pt(pts[(i + 1) % 4], 0.004, 0.015)
                bm.strut(a, b, 0.005, 0.005, recipe=SEAL_BLK, bevel=0.0)
            # Two external stainless/dark-steel barrel hinges along forward/top edge
            e_top_a, e_top_b = pts[2], pts[3]
            if (e_top_a.y + e_top_b.y) < (pts[0].y + pts[1].y):
                e_top_a, e_top_b = pts[0], pts[1]
            for frac in (0.25, 0.75):
                hp = e_top_a.lerp(e_top_b, frac) + n * 0.018
                hdir = (e_top_b - e_top_a).normalized()
                bm.tube([tuple(hp - hdir * 0.032), tuple(hp + hdir * 0.032)], 0.010, STEEL_DARK, sides=6)
            # Flush external latch handle near lower aft corner
            lp = ctr + Vector((0.0, -0.14, -0.08)) + n * 0.016
            bm.box(tuple(lp), (0.014, 0.042, 0.085), GUNMETAL, bevel=0.003, segs=1)

    # Build top/windscreen panes + left/right flat side panes between consecutive canopy stations
    for idx in range(len(canopy_st) - 1):
        z0, wt0, yt0, ws0, ys0 = canopy_st[idx]
        z1, wt1, yt1, ws1, ys1 = canopy_st[idx + 1]
        # Top / windscreen / rear-step facet (last segment 4->5 is solid armored aft bulkhead, not glass!)
        if idx < 4:
            # Windscreens (idx=0 front, idx=2 rear step) and overhead roof glass (idx=1, idx=3)
            out_y = 0.75 if idx in (0, 2) else 1.0
            out_z = 0.65 if idx in (0, 2) else 0.0
            add_framed_pane(
                (-wt0, yt0, z0), (wt0, yt0, z0), (wt1, yt1, z1), (-wt1, yt1, z1),
                out_dir=(0.0, out_y, out_z), frame_w=0.034,
            )
            # Windshield wiper arm on front windscreen (idx == 0)
            if idx == 0:
                bm.tube([(0.02, -0.14, 4.24), (0.04, 0.24, 3.88), (0.04, 0.50, 3.64)], 0.008, RUBBER_DARK, sides=6)
                bm.box((0.04, 0.36, 3.77), (0.014, 0.44, 0.018), RUBBER_DARK, bevel=0.002, segs=1,
                       rot_body=(math.radians(-46.0), 0.0, 0.0))
        else:
            # Solid olive rear canopy fairing behind pilot head (idx=4 -> 5)
            bm.quad([(-wt0, yt0, z0), (wt0, yt0, z0), (wt1, yt1, z1), (-wt1, yt1, z1)],
                    OLIVE_SKIN, smooth=False, out_dir=(0.0, 0.6, -0.8))

        # Left and right flat side canopy panes (crew doors on right side +X for front idx=1 and rear idx=3!)
        for s in (-1.0, 1.0):
            if idx < 4:
                is_door = (s > 0.0 and idx in (1, 3))
                add_framed_pane(
                    (s * ws0, ys0, z0), (s * wt0, yt0, z0), (s * wt1, yt1, z1), (s * ws1, ys1, z1),
                    out_dir=(s, 0.22, 0.0), frame_w=0.032, is_door=is_door,
                )
            else:
                # Solid armored side quarter panel behind rear pilot
                bm.quad([(s * ws0, ys0, z0), (s * wt0, yt0, z0), (s * wt1, yt1, z1), (s * ws1, ys1, z1)],
                        OLIVE_SKIN, smooth=False, out_dir=(s, 0.2, -0.3))

    # Sleek upper wire/cable cutter mounted right above the rear canopy roof crest
    bm.strut((0.0, 1.19, 1.94), (0.0, 1.42, 1.72), 0.016, 0.055, 0.010, 0.026, recipe=STEEL_DARK, bevel=0.002)
    bm.strut((0.0, 1.19, 1.90), (0.0, 1.42, 1.72), 0.008, 0.022, 0.006, 0.014, recipe=BARE_METAL, bevel=0.001)
    bm.strut((0.0, 1.19, 1.62), (0.0, 1.42, 1.72), 0.014, 0.028, 0.010, 0.020, recipe=STEEL_DARK, bevel=0.002)
    # Forward-canting VHF/FM antenna behind mast on upper deck
    bm.tube([(0.0, 1.02, -1.22), (0.0, 1.62, -1.48)], [0.018, 0.007], RUBBER_DARK, sides=6)
    # GPS dome & IFF antenna on upper spine
    bm.revolved([(0.075, 0.0), (0.072, 0.022), (0.045, 0.042), (0.005, 0.048)],
                (0.0, 1.15, -0.78), (0.0, 1.0, 0.0), OLIVE_DARK, sides=10, smooth=True, cap1=True)

    # =========================================================================
    # 4. EXTERIOR-VISIBLE COCKPIT INTERIOR (tub, glare shields, armored seats,
    #    blast divider, and crew flight-suited torsos/shoulders!)
    # =========================================================================
    # Dark interior cockpit floor, side consoles & aft bulkhead so glass never shows hollow daylight!
    bm.box((0.0, -0.34, 2.35), (0.94, 0.14, 3.45), COAMING, bevel=0.0)
    for s in (-1.0, 1.0):
        bm.box((s * 0.44, -0.14, 2.32), (0.18, 0.34, 3.20), COAMING, bevel=0.0)
    # Solid rear armored bulkhead behind rear pilot seat
    bm.box((0.0, 0.48, 0.72), (0.86, 1.28, 0.22), COAMING, bevel=0.0)
    # Front gunner instrument pedestal & glare shield (grounded all the way to floor!)
    bm.box((0.0, -0.06, 3.64), (0.78, 0.56, 0.52), COAMING, bevel=0.0)
    bm.box((0.0, 0.21, 3.54), (0.80, 0.05, 0.38), RUBBER_DARK, bevel=0.0)
    # Rear pilot instrument pedestal & glare shield (grounded cleanly down to floor!) + blast divider
    bm.box((0.0, 0.16, 2.26), (0.80, 0.92, 0.46), COAMING, bevel=0.0)
    bm.box((0.0, 0.60, 2.18), (0.82, 0.05, 0.34), RUBBER_DARK, bevel=0.0)
    bm_glass.quad([(-0.34, 0.62, 2.48), (0.34, 0.62, 2.48), (0.34, 0.98, 2.34), (-0.34, 0.98, 2.34)],
                  CANOPY_GLASS, smooth=False, out_dir=(0.0, 0.3, 0.95))

    # Armored bucket seats + crew flight-suited torsos/shoulders/harnesses (heads are separate turning nodes!)
    for (ey, ez) in ((0.37, 2.98), (0.79, 1.47)):
        # Seat pan & pedestal grounded down to cockpit floor!
        bm.box((0.0, ey - 0.56, ez - 0.12), (0.44, 0.42, 0.40), SEAT_DARK, bevel=0.0)
        # Armored Kevlar seat back, side wings & headrest
        bm.box((0.0, ey - 0.34, ez - 0.24), (0.44, 0.62, 0.08), SEAT_DARK, bevel=0.0)
        for s in (-1.0, 1.0):
            bm.box((s * 0.23, ey - 0.38, ez - 0.14), (0.04, 0.48, 0.22), SEAT_DARK, bevel=0.0)
        bm.box((0.0, ey + 0.02, ez - 0.23), (0.24, 0.18, 0.07), SEAT_DARK, bevel=0.0)
        # Crew torso, shoulders, neck collar & webbing harness straps (matching gunship_cockpit.py)
        _add_ellipsoid(bm, (0.0, ey - 0.33, ez - 0.11), 0.20, 0.22, 0.14, CREW_SUIT, segs=8, rings=4)
        for s in (-1.0, 1.0):
            _add_ellipsoid(bm, (s * 0.185, ey - 0.22, ez - 0.10), 0.085, 0.085, 0.095, CREW_SUIT, segs=6, rings=4)
            bm.tube([(s * 0.10, ey - 0.16, ez - 0.14), (s * 0.11, ey - 0.14, ez - 0.03),
                     (s * 0.11, ey - 0.36, ez + 0.02)], 0.018, WEBBING, sides=4, oval=(1.3, 0.4))
        bm.tube([(0.0, ey - 0.16, ez - 0.06), (0.0, ey - 0.06, ez - 0.03)], 0.062, RUBBER_DARK, sides=6)

    body_obj = bm.finish(glb_node="body", origin_body=(0.0, 0.0, 0.0))
    glass_obj = bm_glass.finish(glb_node="body_glass", origin_body=(0.0, 0.0, 0.0), weighted_normals=False)

    # =========================================================================
    # 5. ARTICULATED CREW HELMETS (`head_front`, `head_rear`) — EXACT COCKPIT HELMETS!
    #    Turn smoothly with the sight (`r.look`) via Turning::CrewHead in rotors.rs!
    # =========================================================================
    head_objs: list[bpy.types.Object] = []
    for node_name, pivot in (("head_front", (0.0, 0.38, 2.96)), ("head_rear", (0.0, 0.80, 1.44))):
        hm = GunshipMesh(node_name, lod=lod, collection=collection)
        px, py, pz = pivot
        # Outer composite olive flight helmet shell (exact 132x148x155 mm dims from gunship_cockpit.py!)
        _add_ellipsoid(hm, (px, py, pz), 0.132, 0.148, 0.155, CREW_HELMET, segs=10, rings=6)
        # Upper visor cover housing
        _add_ellipsoid(hm, (px, py + 0.032, pz + 0.075), 0.134, 0.072, 0.095, RUBBER_DARK, segs=8, rings=4)
        # Dark glossy blast/sun visor (`visor` material catches crisp sky reflection!)
        _add_ellipsoid(hm, (px, py - 0.008, pz + 0.095), 0.128, 0.056, 0.075, VISOR_GLASS, segs=8, rings=4)
        # Ear cups & lower chin/mic boom
        for s in (-1.0, 1.0):
            _add_ellipsoid(hm, (px + s * 0.128, py - 0.022, pz - 0.005), 0.028, 0.058, 0.055, RUBBER_DARK, segs=6, rings=4)
        # Helmet-mounted sight unit (right side +X monocular combiner arm — iconic signature!)
        hm.box((px + 0.145, py - 0.015, pz + 0.035), (0.032, 0.036, 0.096), GUNMETAL, bevel=0.004, segs=1)
        hm.tube([(px + 0.145, py - 0.018, pz + 0.075), (px + 0.075, py - 0.012, pz + 0.165)], 0.007, BARE_METAL, sides=6)
        # Rear counterweight / mount rails
        for s in (-1.0, 1.0):
            hm.box((px + s * 0.052, py + 0.065, pz - 0.142), (0.036, 0.096, 0.012), BARE_METAL, bevel=0.002, segs=1,
                   rot_body=(math.radians(24.0), 0.0, 0.0))
        head_objs.append(hm.finish(glb_node=node_name, origin_body=pivot))

    return [body_obj, glass_obj, *head_objs]
