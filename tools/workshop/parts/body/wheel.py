"""Full-detail automotive wheel, all-terrain tyre, six-spoke alloy rim, and disc brake assembly.

Built in local coordinates around the wheel hub centre `(0, 0, 0)` with exact tyre radius
(default 0.400 m for Kodiak pickup), so each wheel exports as its own animated GLB node
(`wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr`) plus non-spinning brake caliper knuckles
(`knuckle_fl`, `knuckle_fr`) that steer cleanly with the front hubs.
"""

from __future__ import annotations

import math
import bpy
from mathutils import Vector

from .surface import BodyMesh


def build_truck_wheel(
    name: str,
    hub_car: tuple[float, float, float],
    side: int,
    radius: float = 0.415,
    width: float = 0.285,
    rim_radius: float = 0.228,
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> bpy.types.Object:
    """Build one complete rotating pickup wheel (tyre + tread blocks + sidewall lettering +
    deep-dish six-spoke alloy rim + lug nuts + valve stem + ventilated brake disc) around its hub pivot.

    `side = +1` for right-side wheels (+X faces outboard), `-1` for left-side wheels (-X faces outboard).
    """
    h = float(side)
    hw = width * 0.5
    bm = BodyMesh(name, lod=lod, collection=collection)

    tyre_rec = "tyre"
    alloy_rec = "metal_bare:#d4dae0,0.12"
    alloy_dark_rec = "metal_anodised:#1b1f25,0.30"
    chrome_rec = "metal_chrome:#e0e6ec,0.06"
    rotor_rec = "metal_bare:#a8aeb5,0.28"
    hat_rec = "metal_cast:#383c42,0.48"
    cap_rec = "plastic_hard:#181b20,0.25"

    # ---- 1. Smooth toroidal tyre carcass (closed profile so normals recalc 100% outward on BOTH sides!) ----
    n_circ = 32 if lod == "full" else (22 if lod == "tv" else 16)
    s = radius / 0.415
    tyre_profile = [
        (rim_radius - 0.012, -hw * 0.78),
        (rim_radius + 0.014, -hw * 0.91),
        (rim_radius + 0.062 * s, -hw * 1.01),
        (rim_radius + 0.128 * s, -hw * 0.99),
        (radius - 0.024 * s, -hw * 0.90),
        (radius - 0.012 * s, -hw * 0.76),
        (radius - 0.010 * s, -hw * 0.36),
        (radius - 0.009 * s, 0.0),
        (radius - 0.010 * s,  hw * 0.36),
        (radius - 0.012 * s,  hw * 0.76),
        (radius - 0.024 * s,  hw * 0.90),
        (rim_radius + 0.128 * s,  hw * 0.99),
        (rim_radius + 0.062 * s,  hw * 1.01),
        (rim_radius + 0.014,  hw * 0.91),
        (rim_radius - 0.012,  hw * 0.78),
    ]
    cx, cy, cz = hub_car
    bm.revolved(
        [(r, x * h) for r, x in tyre_profile],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=tyre_rec,
        sides=n_circ,
        smooth=True,
        closed_profile=True,
    )

    # ---- 2. All-terrain sculpted tread blocks (deep snow-packing grooves + clean outward normals!) ----
    if lod in ("full", "tv"):
        n_lugs = 24 if lod == "full" else 18
        r_base = radius - 0.013 * s
        r_top = radius + 0.002 * s
        for k in range(n_lugs):
            ang = 2.0 * math.pi * k / n_lugs
            da = (2.0 * math.pi / n_lugs) * 0.37
            for sgn in (-1.0, 1.0):
                a0 = ang + (0.0 if sgn > 0 else math.pi / n_lugs)
                a1 = a0 + da
                x0 = h * sgn * hw * 0.34
                x1 = h * sgn * hw * 0.87
                skew = 0.045 * sgn
                ring0 = [
                    (cx + x0, cy + r_base * math.cos(a0), cz + r_base * math.sin(a0)),
                    (cx + x1, cy + (r_base - 0.006 * s) * math.cos(a0 + skew), cz + (r_base - 0.006 * s) * math.sin(a0 + skew)),
                    (cx + x1, cy + (r_base - 0.006 * s) * math.cos(a1 + skew), cz + (r_base - 0.006 * s) * math.sin(a1 + skew)),
                    (cx + x0, cy + r_base * math.cos(a1), cz + r_base * math.sin(a1)),
                ]
                ring1 = [
                    (cx + x0 * 0.96 + h * sgn * 0.005, cy + r_top * math.cos(a0 + 0.008), cz + r_top * math.sin(a0 + 0.008)),
                    (cx + x1 * 0.95, cy + (r_top - 0.005 * s) * math.cos(a0 + skew + 0.008), cz + (r_top - 0.005 * s) * math.sin(a0 + skew + 0.008)),
                    (cx + x1 * 0.95, cy + (r_top - 0.005 * s) * math.cos(a1 + skew - 0.008), cz + (r_top - 0.005 * s) * math.sin(a1 + skew - 0.008)),
                    (cx + x0 * 0.96 + h * sgn * 0.005, cy + r_top * math.cos(a1 - 0.008), cz + r_top * math.sin(a1 - 0.008)),
                ]
                bm.loft_rings([ring0, ring1], tyre_rec, closed_ring=True, cap0=False, cap1=True, smooth=False)

            if lod == "full":
                ac0 = ang + da * 0.45
                ac1 = ac0 + da * 0.85
                xc0 = -h * hw * 0.24
                xc1 = h * hw * 0.24
                r0_c = [
                    (cx + xc0, cy + r_base * math.cos(ac0), cz + r_base * math.sin(ac0)),
                    (cx + xc1, cy + r_base * math.cos(ac0 + 0.03), cz + r_base * math.sin(ac0 + 0.03)),
                    (cx + xc1, cy + r_base * math.cos(ac1 + 0.03), cz + r_base * math.sin(ac1 + 0.03)),
                    (cx + xc0, cy + r_base * math.cos(ac1), cz + r_base * math.sin(ac1)),
                ]
                r1_c = [
                    (cx + xc0 * 0.90, cy + r_top * math.cos(ac0 + 0.006), cz + r_top * math.sin(ac0 + 0.006)),
                    (cx + xc1 * 0.90, cy + r_top * math.cos(ac0 + 0.024), cz + r_top * math.sin(ac0 + 0.024)),
                    (cx + xc1 * 0.90, cy + r_top * math.cos(ac1 + 0.024), cz + r_top * math.sin(ac1 + 0.024)),
                    (cx + xc0 * 0.90, cy + r_top * math.cos(ac1 - 0.006), cz + r_top * math.sin(ac1 - 0.006)),
                ]
                bm.loft_rings([r0_c, r1_c], tyre_rec, closed_ring=True, cap0=False, cap1=True, smooth=False)

    # ---- 3. Sidewall relief blocks / shoulder buttresses (subtle sculpted rubber detail) ----
    if lod == "full":
        r_sw_in = rim_radius + 0.062 * s
        r_sw_out = rim_radius + 0.098 * s
        x_sw_base = h * hw * 0.990
        x_sw_top = h * (hw * 1.015)
        for arc in range(4):
            base_a = arc * (math.pi * 0.5) + 0.22
            for g in range(6):
                ga = base_a + g * 0.165
                w_ang = 0.058 if (g % 2 == 0) else 0.038
                r_lo = r_sw_in + (0.005 if g % 3 == 0 else 0.0)
                r_hi = r_sw_out - (0.004 if g % 2 == 1 else 0.0)
                b_ring = [
                    (cx + x_sw_base, cy + r_lo * math.cos(ga), cz + r_lo * math.sin(ga)),
                    (cx + x_sw_base, cy + r_hi * math.cos(ga), cz + r_hi * math.sin(ga)),
                    (cx + x_sw_base, cy + r_hi * math.cos(ga + w_ang), cz + r_hi * math.sin(ga + w_ang)),
                    (cx + x_sw_base, cy + r_lo * math.cos(ga + w_ang), cz + r_lo * math.sin(ga + w_ang)),
                ]
                t_ring = [
                    (cx + x_sw_top, cy + (r_lo + 0.002) * math.cos(ga + 0.004), cz + (r_lo + 0.002) * math.sin(ga + 0.004)),
                    (cx + x_sw_top, cy + (r_hi - 0.002) * math.cos(ga + 0.004), cz + (r_hi - 0.002) * math.sin(ga + 0.004)),
                    (cx + x_sw_top, cy + (r_hi - 0.002) * math.cos(ga + w_ang - 0.004), cz + (r_hi - 0.002) * math.sin(ga + w_ang - 0.004)),
                    (cx + x_sw_top, cy + (r_lo + 0.002) * math.cos(ga + w_ang - 0.004), cz + (r_lo + 0.002) * math.sin(ga + w_ang - 0.004)),
                ]
                bm.loft_rings([b_ring, t_ring], tyre_rec, closed_ring=True, cap0=False, cap1=True, smooth=False)

    # ---- 4. Deep-dish alloy rim: bright machined outer lip + dark recessed inner barrel ----
    rim_sides = 32 if lod == "full" else (22 if lod == "tv" else 16)
    outer_lip_profile = [
        (rim_radius + 0.004, hw * 0.78),
        (rim_radius + 0.009, hw * 0.85),
        (rim_radius - 0.004, hw * 0.88),
        (rim_radius - 0.017, hw * 0.85),
        (rim_radius - 0.022, hw * 0.62),
        (rim_radius - 0.014, hw * 0.62),
        (rim_radius - 0.012, hw * 0.76),
    ]
    bm.revolved(
        [(r, x * h) for r, x in outer_lip_profile],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=alloy_rec,
        sides=rim_sides,
        smooth=True,
        closed_profile=True,
    )
    # Deep dark recessed inner barrel behind the spokes so spoke openings & brake rotor read with real depth!
    inner_barrel_profile = [
        (rim_radius - 0.020, hw * 0.64),
        (rim_radius - 0.025, hw * 0.25),
        (rim_radius - 0.026, -hw * 0.68),
        (rim_radius + 0.004, -hw * 0.78),
        (rim_radius + 0.008, -hw * 0.72),
        (rim_radius - 0.015, -hw * 0.62),
        (rim_radius - 0.014, hw * 0.62),
    ]
    bm.revolved(
        [(r, x * h) for r, x in inner_barrel_profile],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=alloy_dark_rec,
        sides=rim_sides,
        smooth=True,
        closed_profile=True,
    )

    # ---- 5. Deep-dish sculpted six-spoke alloy face (curves deeply inward toward recessed hub!) ----
    hub_r = 0.072
    spoke_r_out = rim_radius - 0.017
    for k in range(6):
        ang = k * (math.pi / 3.0)
        ca, sa = math.cos(ang), math.sin(ang)
        ty, tz = -sa, ca
        # Concave 5 cm dish from outer rim flange (hw*0.80) down into deep hub bowl (hw*0.42)!
        stations = [
            # (r, x_front, x_back, half_w_front, half_w_back)
            (hub_r * 0.90, hw * 0.44, hw * 0.16, 0.024, 0.030),
            (hub_r + (spoke_r_out - hub_r) * 0.34, hw * 0.54, hw * 0.26, 0.022, 0.029),
            (hub_r + (spoke_r_out - hub_r) * 0.70, hw * 0.69, hw * 0.42, 0.019, 0.026),
            (spoke_r_out + 0.005, hw * 0.80, hw * 0.54, 0.024, 0.032),
        ]
        rings = []
        for r, xf, xb, wf, wb in stations:
            ring = [
                (cx + h * xf, cy + r * ca - wf * 0.72 * ty, cz + r * sa - wf * 0.72 * tz),
                (cx + h * xf, cy + r * ca + wf * 0.72 * ty, cz + r * sa + wf * 0.72 * tz),
                (cx + h * (xf - 0.012), cy + r * ca + wb * ty, cz + r * sa + wb * tz),
                (cx + h * xb, cy + r * ca + wb * 0.85 * ty, cz + r * sa + wb * 0.85 * tz),
                (cx + h * xb, cy + r * ca - wb * 0.85 * ty, cz + r * sa - wb * 0.85 * tz),
                (cx + h * (xf - 0.012), cy + r * ca - wb * ty, cz + r * sa - wb * tz),
            ]
            rings.append(ring)
        bm.loft_rings(rings, alloy_rec, closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Deep recessed center hub bowl & lug pocket
    hub_profile = [
        (0.001, hw * 0.58),
        (0.035, hw * 0.58),
        (0.043, hw * 0.54),
        (0.043, hw * 0.34),
        (0.072, hw * 0.36),
        (0.084, hw * 0.46),
        (0.084, hw * 0.16),
        (0.001, hw * 0.16),
    ]
    bm.revolved(
        [(r, x * h) for r, x in hub_profile],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=alloy_rec,
        sides=24 if lod == "full" else 16,
        smooth=True,
        closed_profile=True,
    )
    # Dark center hub emblem cap
    bm.revolved(
        [(0.001, hw * 0.600), (0.033, hw * 0.600), (0.038, hw * 0.576), (0.001, hw * 0.576)],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=cap_rec,
        sides=18 if lod == "full" else 12,
        smooth=True,
        closed_profile=True,
    )

    # Six hexagonal chrome lug nuts deeply seated in the hub pocket
    if lod in ("full", "tv"):
        lug_r = 0.058
        for k in range(6):
            ang = k * (math.pi / 3.0) + math.pi / 6.0
            ly = cy + lug_r * math.cos(ang)
            lz = cz + lug_r * math.sin(ang)
            bm.tube(
                [(cx + h * hw * 0.34, ly, lz), (cx + h * hw * 0.52, ly, lz)],
                [0.0115, 0.0095],
                chrome_rec,
                sides=6,
                cap0=False,
                cap1=True,
                smooth=False,
            )

    # Small rubber & brass valve stem on inner lip
    if lod == "full":
        v_r = rim_radius - 0.023
        bm.tube(
            [(cx + h * hw * 0.70, cy + v_r, cz), (cx + h * hw * 0.76, cy + v_r - 0.020, cz)],
            [0.0055, 0.0042],
            cap_rec,
            sides=8,
            cap0=False,
            cap1=True,
            smooth=True,
        )

    # ---- 6. Prominent machined steel ventilated brake disc (rotor) & cast-iron hat right behind spokes! ----
    rotor_r = rim_radius * 0.79
    rotor_x = h * hw * 0.08
    rotor_profile = [
        (0.055, rotor_x + h * 0.036),
        (0.092, rotor_x + h * 0.034),
        (0.100, rotor_x + h * 0.012),
        (rotor_r, rotor_x + h * 0.012),
        (rotor_r, rotor_x - h * 0.014),
        (0.096, rotor_x - h * 0.014),
        (0.055, rotor_x - h * 0.024),
    ]
    bm.revolved(
        rotor_profile,
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=rotor_rec,
        sides=24 if lod == "full" else 16,
        smooth=True,
        closed_profile=True,
    )
    # Dark cast-iron rotor center hat
    bm.revolved(
        [(0.052, rotor_x + h * 0.040), (0.090, rotor_x + h * 0.038), (0.098, rotor_x + h * 0.015), (0.052, rotor_x + h * 0.015)],
        center_car=(cx, cy, cz),
        axis_car=(1.0, 0.0, 0.0),
        recipe=hat_rec,
        sides=18 if lod == "full" else 12,
        smooth=True,
        closed_profile=True,
    )

    return bm.finish(glb_node=name, origin_car=hub_car)


def build_brake_caliper(
    name: str,
    hub_car: tuple[float, float, float],
    side: int,
    rim_radius: float = 0.228,
    width: float = 0.285,
    is_front: bool = True,
    lod: str = "full",
    collection: bpy.types.Collection | None = None,
) -> bpy.types.Object:
    """Cast brake caliper hugging the brake disc edge. Mounted on steered knuckle for front wheels."""
    h = float(side)
    hw = width * 0.5
    cx, cy, cz = hub_car
    bm = BodyMesh(name, lod=lod, collection=collection)
    caliper_rec = "metal_cast:#4a4e54,0.44"
    rotor_r = rim_radius * 0.79
    z_off = -rotor_r * 0.84 if is_front else rotor_r * 0.82
    y_off = 0.030
    bm.rounded_box(
        (cx + h * hw * 0.12, cy + y_off, cz + z_off),
        (0.074, 0.145, 0.076),
        caliper_rec,
        bevel=0.012,
        segs=2,
    )
    return bm.finish(glb_node=name if is_front else "static", origin_car=hub_car if is_front else None)
