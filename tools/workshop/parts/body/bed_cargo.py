"""Truck bed interior (corrugated ribbed bed liner, sculpted inner wheel arches, top rail caps,
tubular steel bed rails, corner tie-down hooks), cross-bed tool chest, and the molded red-orange
rescue hard-case with ribs, draw latches, recessed carry handle, ratchet straps, and stencil.
"""

from __future__ import annotations

import math
import bpy

from .surface import AXLE_R, BodyMesh, flank_x, smoothstep

LINER_REC = "rubber:#121417,0.18"
CAP_REC = "plastic_hard:#16191e,0.15"
STEEL_REC = "metal_bare:#b4bcc4,0.18"
CHROME_REC = "metal_chrome:#dce2e8,0.08"
DARK_STEEL = "metal_anodised:#22262c,0.22"
CASE_ORANGE = "paint_gloss:#d63210,0.22"
CASE_GASKET = "rubber:#14161a,0.18"
STRAP_REC = "webbing:#181b1f,0.28"
STENCIL_GREEN = "decal:#12683a,0.18"
STENCIL_WHITE = "lettering:#ece8dc,0.16"


def _build_bed_liner_and_rails(bm: BodyMesh, lod: str) -> None:
    """Ribbed black spray-in bed liner, inner wheel arches, molded rail caps, steel rails & tie-downs."""
    z_front = -0.825
    z_rear = -3.025
    y_floor = 0.720
    x_wall = 0.835

    # ---- 1. Corrugated ribbed bed floor (smooth rounded ribs running fore-to-aft!) ----
    n_ribs = 11 if lod == "full" else 7
    nx = n_ribs * 4 + 1
    floor_pts = []
    for iz in (0, 1):
        z = z_front if iz == 0 else z_rear
        row = []
        for ix in range(nx):
            u = -1.0 + 2.0 * ix / (nx - 1)
            x = u * (x_wall - 0.01)
            # Smooth sinusoidal-trapezoid corrugation 14 mm tall
            phase = ix % 4
            dy = 0.014 if phase in (1, 2) else 0.0
            row.append((x, y_floor + dy, z))
        floor_pts.append(row)
    bm.grid(floor_pts, LINER_REC, smooth=True, out_dir_car=(0.0, 1.0, 0.0))

    # Bed floor underside closure (dark undercoating)
    bm.rounded_box((0.0, y_floor - 0.030, (z_front + z_rear) * 0.5), (1.70, 0.055, abs(z_rear - z_front)), LINER_REC, bevel=0.008, segs=1)

    # Inner bed side walls + corrugated front bulkhead
    bm.rounded_box((0.0, 0.945, z_front), (1.68, 0.45, 0.032), LINER_REC, bevel=0.006, segs=1)
    for h in (-1.0, 1.0):
        # Inner side wall panel
        bm.rounded_box((h * (x_wall + 0.015), 0.945, (z_front + z_rear) * 0.5), (0.032, 0.45, abs(z_rear - z_front)), LINER_REC, bevel=0.006, segs=1)

        # Sculpted curved inner wheel-arch tubs inside the bed (round-topped housings over rear wheels!)
        n_tub = 12 if lod == "full" else 8
        tub_rings = []
        for x_off in (0.585, 0.625, 0.840):
            ring = []
            for i in range(n_tub + 1):
                t = i / n_tub
                ang = math.pi * t
                # Smooth arch spanning z = -2.52 .. -1.44, rising to y = 0.945
                dz = -0.545 * math.cos(ang)
                dy = 0.245 * (math.sin(ang) ** 0.72)
                if x_off < 0.60:
                    dy *= 0.88
                    dz *= 0.95
                ring.append((h * x_off, y_floor + dy, AXLE_R + dz))
            tub_rings.append(ring)
        bm.grid(tub_rings, LINER_REC, smooth=True, out_dir_car=(-h * 0.5, 1.0, 0.0))
        # Inner vertical cap of wheel tub facing bed center (tucked smoothly inside arch curve)
        bm.rounded_box((h * 0.620, y_floor + 0.095, AXLE_R), (0.024, 0.185, 0.86), LINER_REC, bevel=0.022, segs=2)

        # ---- 2. Molded black top bed-rail protector caps with recessed stake pockets ----
        cap_rings = []
        for iz in range(13):
            z = z_rear + (z_front - z_rear) * iz / 12.0
            x_out = flank_x(1.170, z, with_flare=False)
            cap_rings.append([
                (h * (x_out + 0.006), 1.152, z),
                (h * (x_out + 0.006), 1.184, z),
                (h * (x_out - 0.015), 1.196, z),
                (h * (x_wall - 0.006), 1.196, z),
                (h * (x_wall - 0.012), 1.168, z),
                (h * (x_out - 0.010), 1.152, z),
            ])
        bm.loft_rings(cap_rings, CAP_REC, closed_ring=True, cap0=True, cap1=True, smooth=True)
        # Stake pocket recessed covers at front & rear of bed rail
        for z_sp in (-0.96, -2.92):
            bm.rounded_box((h * 0.89, 1.198, z_sp), (0.056, 0.006, 0.078), LINER_REC, bevel=0.002, segs=1)

        # ---- 3. Tubular brushed-steel tie-down bed rails along both bed tops ----
        z_r0, z_r1 = -2.84, -1.24
        for z_st in (z_r0, z_r1):
            bm.rounded_box((h * 0.892, 1.216, z_st), (0.052, 0.044, 0.072), DARK_STEEL, bevel=0.008, segs=2)
        bm.tube(
            [
                (h * 0.892, 1.212, z_r0),
                (h * 0.892, 1.256, z_r0 + 0.08),
                (h * 0.892, 1.258, z_r1 - 0.08),
                (h * 0.892, 1.212, z_r1),
            ],
            0.019, STEEL_REC, sides=10,
        )

        # ---- 4. Four forged steel corner tie-down hooks bolted inside bed ----
        for z_td in (-1.32, -2.86):
            # Mounting plate on lower inner bed wall
            bm.rounded_box((h * 0.818, 0.820, z_td), (0.016, 0.068, 0.068), DARK_STEEL, bevel=0.003, segs=1)
            # D-ring tie-down loop
            loop_pts = [
                (h * 0.810, 0.836, z_td - 0.022),
                (h * 0.772, 0.816, z_td - 0.026),
                (h * 0.768, 0.796, z_td),
                (h * 0.772, 0.816, z_td + 0.026),
                (h * 0.810, 0.836, z_td + 0.022),
            ]
            bm.tube(loop_pts, 0.0075, STEEL_REC, sides=8, cap0=True, cap1=True)


def _build_toolbox_and_rescue_case(bm: BodyMesh, lod: str) -> None:
    """Low-profile cross-bed aluminum toolbox + proper molded red-orange hard-shell rescue case
    (structural ribs, stepped gasket seal, over-center latches, recessed folding handle, ratchet straps, stencil).
    """
    # ---- 1. Low-profile cross-bed tool chest tucked against front bed bulkhead (below rear glass!) ----
    bm.rounded_box((0.0, 0.905, -1.035), (1.62, 0.355, 0.355), DARK_STEEL, bevel=0.014, segs=2)
    bm.rounded_box((0.0, 1.098, -1.035), (1.65, 0.056, 0.382), STEEL_REC, bevel=0.012, segs=2)
    for z_cr in (-1.13, -0.94):
        bm.rounded_box((0.0, 1.126, z_cr), (1.50, 0.008, 0.028), STEEL_REC, bevel=0.003, segs=1)
    bm.rounded_box((0.0, 1.025, -1.212), (0.145, 0.072, 0.016), CAP_REC, bevel=0.004, segs=1)
    bm.rounded_box((0.0, 1.025, -1.220), (0.095, 0.026, 0.012), CHROME_REC, bevel=0.003, segs=1)

    # ---- 2. Proper molded red-orange rescue case (`X = -0.49..+0.49`, `Y = 0.735..1.168`, `Z = -2.38..-1.60`) ----
    zc = -1.990
    hx, hz = 0.485, 0.388

    # Rounded-corner horizontal ring generator (smooth 45 mm corner radius!)
    def case_ring(y: float, rx: float, rz: float, corner_r: float = 0.048) -> list[tuple[float, float, float]]:
        pts = []
        n_c = 4 if lod == "full" else 2
        corners = [
            (rx - corner_r, rz - corner_r, 0.0),
            (-(rx - corner_r), rz - corner_r, math.pi * 0.5),
            (-(rx - corner_r), -(rz - corner_r), math.pi),
            (rx - corner_r, -(rz - corner_r), math.pi * 1.5),
        ]
        for cx0, cz0, a0 in corners:
            for k in range(n_c + 1):
                a = a0 + (math.pi * 0.5) * k / n_c
                pts.append((cx0 + corner_r * math.cos(a), y, zc + cz0 + corner_r * math.sin(a)))
        return pts

    tub_rings = [
        case_ring(0.735, hx * 0.91, hz * 0.90, 0.042),
        case_ring(0.762, hx * 0.95, hz * 0.94, 0.046),
        case_ring(1.030, hx * 0.98, hz * 0.98, 0.048),
        case_ring(1.052, hx * 1.02, hz * 1.02, 0.050),
        case_ring(1.070, hx * 1.02, hz * 1.02, 0.050),
    ]
    bm.loft_rings(tub_rings, CASE_ORANGE, closed_ring=True, cap0=True, cap1=False, smooth=True)

    gask_rings = [
        case_ring(1.068, hx * 1.01, hz * 1.01, 0.049),
        case_ring(1.088, hx * 1.01, hz * 1.01, 0.049),
    ]
    bm.loft_rings(gask_rings, CASE_GASKET, closed_ring=True, cap0=False, cap1=False, smooth=True)

    lid_rings = [
        case_ring(1.086, hx * 1.02, hz * 1.02, 0.050),
        case_ring(1.115, hx * 1.02, hz * 1.02, 0.050),
        case_ring(1.152, hx * 0.96, hz * 0.95, 0.046),
        case_ring(1.168, hx * 0.91, hz * 0.90, 0.042),
    ]
    bm.loft_rings(lid_rings, CASE_ORANGE, closed_ring=True, cap0=False, cap1=True, smooth=True)

    for rx_rib in (-0.385, -0.220, 0.220, 0.385):
        bm.rounded_box((rx_rib, 1.176, zc), (0.046, 0.022, 0.62), CASE_ORANGE, bevel=0.008, segs=2)
    for rx_w in (-0.36, -0.14, 0.14, 0.36):
        bm.rounded_box((rx_w, 0.895, zc - hz * 0.97), (0.032, 0.24, 0.026), CASE_ORANGE, bevel=0.007, segs=1)
        bm.rounded_box((rx_w, 0.895, zc + hz * 0.97), (0.032, 0.24, 0.026), CASE_ORANGE, bevel=0.007, segs=1)

    for sx in (-1.0, 1.0):
        for sz in (-1.0, 1.0):
            bm.rounded_box((sx * (hx - 0.02), 1.115, zc + sz * (hz - 0.02)), (0.068, 0.072, 0.068), CASE_GASKET, bevel=0.014, segs=2)

    for lx in (-0.215, 0.215):
        bm.rounded_box((lx, 1.075, zc - hz - 0.012), (0.076, 0.118, 0.026), CAP_REC, bevel=0.006, segs=2)
        bm.rounded_box((lx, 1.038, zc - hz - 0.024), (0.064, 0.064, 0.016), CASE_GASKET, bevel=0.005, segs=1)
        bm.rounded_box((lx, 1.098, zc - hz - 0.022), (0.044, 0.014, 0.012), CHROME_REC, bevel=0.003, segs=1)

    bm.rounded_box((0.0, 0.985, zc - hz - 0.002), (0.230, 0.095, 0.024), CASE_GASKET, bevel=0.008, segs=2)
    bm.tube(
        [
            (-0.088, 1.005, zc - hz - 0.008),
            (-0.088, 0.962, zc - hz - 0.028),
            ( 0.088, 0.962, zc - hz - 0.028),
            ( 0.088, 1.005, zc - hz - 0.008),
        ],
        0.012, CAP_REC, sides=8,
    )
    bm.tube([(-0.145, 0.985, zc - hz), (-0.145, 0.985, zc - hz - 0.020)], [0.014, 0.012], DARK_STEEL, sides=10)

    for sx in (-0.305, 0.305):
        strap_path = [
            (sx, 0.728, zc - hz - 0.015),
            (sx, 0.765, zc - hz + 0.010),
            (sx, 1.055, zc - hz - 0.016),
            (sx, 1.135, zc - hz - 0.012),
            (sx, 1.178, zc - hz + 0.042),
            (sx, 1.182, zc + hz - 0.042),
            (sx, 1.135, zc + hz + 0.012),
            (sx, 1.055, zc + hz + 0.016),
            (sx, 0.765, zc + hz - 0.010),
            (sx, 0.728, zc + hz + 0.015),
        ]
        ribbon_rings = []
        hw_s = 0.028
        th_s = 0.005
        for i, (px, py, pz) in enumerate(strap_path):
            ny = 1.0 if py > 1.16 else 0.0
            nz = -1.0 if pz < zc and py <= 1.16 else (1.0 if pz > zc and py <= 1.16 else 0.0)
            ribbon_rings.append([
                (px - hw_s, py, pz),
                (px + hw_s, py, pz),
                (px + hw_s, py + ny * th_s, pz + nz * th_s),
                (px - hw_s, py + ny * th_s, pz + nz * th_s),
            ])
        bm.loft_rings(ribbon_rings, STRAP_REC, closed_ring=True, cap0=True, cap1=True, smooth=False)

        bm.rounded_box((sx, 1.190, zc - 0.195), (0.086, 0.026, 0.105), STEEL_REC, bevel=0.005, segs=2)
        bm.rounded_box((sx, 1.204, zc - 0.195), (0.056, 0.008, 0.050), DARK_STEEL, bevel=0.002, segs=1)

    bm.rounded_box((0.0, 1.171, zc), (0.310, 0.006, 0.365), STENCIL_GREEN, bevel=0.002, segs=1)


def build_bed_and_cargo(lod: str = "full", collection: bpy.types.Collection | None = None) -> list[bpy.types.Object]:
    """Build bed liner, rails, tie-downs, toolbox, and molded rescue case."""
    bm = BodyMesh("bed_cargo", lod=lod, collection=collection)
    _build_bed_liner_and_rails(bm, lod)
    _build_toolbox_and_rescue_case(bm, lod)
    return [bm.finish(glb_node="bed_cargo")]
