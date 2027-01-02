#!/usr/bin/env python3
"""Build a detailed airfield fuel truck (`near` <= 4,900 tris, `far` <= 290 tris) and patch it
into `core/assets/scenery/scenery.gws` while preserving every other scenery item verbatim.

Upgrades the apron fuel trucks behind the attack helicopter with:
  - Sculpted conventional cab: recessed windscreen & side/rear windows (`glass`), black seals,
    twin wiper arms, West Coast side mirrors on brackets, perforated boarding steps & grab handles,
    heavy steel front bumper with tow hooks & fog lamps, slatted radiator grille, headlamps &
    amber turn signals, roof visor, 5 clearance lamps, amber rotating beacon & exhaust stack.
  - Real dark rubber heavy-truck tyres (front steer + rear tandem duals) with recessed steel rims.
  - Elliptical aviation fuel tank with stiffening bands, top non-slip walkway with safety rails,
    3 manhole domes, rear ladder, side/rear hose & pumping cabinet with roll-up shutter & fire
    extinguisher, hazard diamonds, and red-white retroreflective conspicuity tape.

Bounds match existing `fuel_truck` in `scenery.gws`:
  X in [-1.45, +1.45], Y in [0.00, 3.06], Z in [-4.82, +4.82] (+Z forward cab, -Z rear tank).
"""

from __future__ import annotations

import math
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
SCENERY_PATH = ROOT / "core/assets/scenery/scenery.gws"

# Material IDs from core/assets/scenery/pack.py:
#   0 foliage, 1 wood, 2 wall, 3 stone, 4 concrete, 5 roof, 6 metal, 7 glass
MAT_CONCRETE = 4  # matte non-specular (rubber tyres, dark tread, anti-skid walkway)
MAT_METAL = 6     # painted & brushed truck metal
MAT_GLASS = 7     # tinted reflective cab windows & lamp lenses


class SceneryMesh:
    """Compact vertex-colored mesh builder writing directly to GWSCENE1 vertex records."""

    def __init__(self) -> None:
        self.verts: list[tuple[float, float, float, float, float, float, int, tuple[float, float, float], float]] = []
        self.indices: list[int] = []

    def _add_v(
        self,
        p: tuple[float, float, float],
        n: tuple[float, float, float],
        mat: int,
        rgb_lin: tuple[float, float, float],
        openness: float,
    ) -> int:
        L = math.sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
        if L > 1e-8:
            n = (n[0] / L, n[1] / L, n[2] / L)
        else:
            n = (0.0, 1.0, 0.0)
        # Subtle height-based ground contact occlusion (darkens underbody near Y=0)
        y_ao = 0.42 + 0.58 * min(1.0, max(0.0, p[1] / 1.15))
        up_ao = 0.72 + 0.28 * (n[1] * 0.5 + 0.5)
        op = max(0.08, min(1.0, openness * y_ao * up_ao))
        idx = len(self.verts)
        self.verts.append((p[0], p[1], p[2], n[0], n[1], n[2], mat, rgb_lin, op))
        return idx

    def quad(
        self,
        p0: tuple[float, float, float],
        p1: tuple[float, float, float],
        p2: tuple[float, float, float],
        p3: tuple[float, float, float],
        mat: int,
        rgb: tuple[float, float, float],
        openness: float = 0.92,
        out_hint: tuple[float, float, float] | None = None,
    ) -> None:
        ax, ay, az = p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]
        bx, by, bz = p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]
        nx, ny, nz = ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx
        pts = [p0, p1, p2, p3]
        if out_hint is not None and (nx * out_hint[0] + ny * out_hint[1] + nz * out_hint[2]) < 0.0:
            nx, ny, nz = -nx, -ny, -nz
            pts = [p0, p3, p2, p1]
        i0 = self._add_v(pts[0], (nx, ny, nz), mat, rgb, openness)
        i1 = self._add_v(pts[1], (nx, ny, nz), mat, rgb, openness)
        i2 = self._add_v(pts[2], (nx, ny, nz), mat, rgb, openness)
        i3 = self._add_v(pts[3], (nx, ny, nz), mat, rgb, openness)
        self.indices.extend((i0, i1, i2, i0, i2, i3))

    def box(
        self,
        lo: tuple[float, float, float],
        hi: tuple[float, float, float],
        mat: int,
        rgb: tuple[float, float, float],
        openness: float = 0.92,
    ) -> None:
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        self.quad((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1), mat, rgb, openness, (0, 0, 1))
        self.quad((x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0), mat, rgb, openness, (0, 0, -1))
        self.quad((x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1), mat, rgb, openness, (1, 0, 0))
        self.quad((x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0), mat, rgb, openness, (-1, 0, 0))
        self.quad((x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0), mat, rgb, openness, (0, 1, 0))
        self.quad((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1), mat, rgb, openness * 0.65, (0, -1, 0))

    def prism_z(
        self,
        profile_yz: list[tuple[float, float]],
        x0: float,
        x1: float,
        mat: int,
        rgb: tuple[float, float, float],
        openness: float = 0.92,
    ) -> None:
        """Extrude a closed 2D (y, z) side profile laterally from x0 to x1."""
        n = len(profile_yz)
        cy = sum(p[0] for p in profile_yz) / n
        cz = sum(p[1] for p in profile_yz) / n
        for i in range(n):
            y0, z0 = profile_yz[i]
            y1, z1 = profile_yz[(i + 1) % n]
            my, mz = (y0 + y1) * 0.5 - cy, (z0 + z1) * 0.5 - cz
            self.quad((x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1), mat, rgb, openness, (0.0, my, mz))
        # Fan caps on left (x0) and right (x1)
        for sx, nx in ((x0, -1.0), (x1, 1.0)):
            ic = self._add_v((sx, cy, cz), (nx, 0.0, 0.0), mat, rgb, openness)
            ring = [self._add_v((sx, y, z), (nx, 0.0, 0.0), mat, rgb, openness) for y, z in profile_yz]
            # Check winding of first triangle
            a, b = profile_yz[0], profile_yz[1]
            # Vector in YZ: (a - c) x (b - c) has X component = (a.y-cy)*(b.z-cz) - (a.z-cz)*(b.y-cy)
            cross_x = (a[0] - cy) * (b[1] - cz) - (a[1] - cz) * (b[0] - cy)
            flip = (cross_x * nx) < 0.0
            for i in range(n):
                j = (i + 1) % n
                if flip:
                    self.indices.extend((ic, ring[j], ring[i]))
                else:
                    self.indices.extend((ic, ring[i], ring[j]))

    def cylinder_z(
        self,
        stations: list[tuple[float, float, float, float]],
        sides: int,
        mat: int,
        rgb: tuple[float, float, float],
        openness: float = 0.94,
        cap0: bool = True,
        cap1: bool = True,
    ) -> None:
        """Elliptical loft along Z: stations = [(z, cy, rx, ry), ...]."""
        rings: list[list[int]] = []
        for z, cy, rx, ry in stations:
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                ca, sa = math.cos(a), math.sin(a)
                x = rx * ca
                y = cy + ry * sa
                ring.append(self._add_v((x, y, z), (ca / max(rx, 0.05), sa / max(ry, 0.05), 0.0), mat, rgb, openness))
            rings.append(ring)
        for i in range(len(rings) - 1):
            r0, r1 = rings[i], rings[i + 1]
            for k in range(sides):
                k1 = (k + 1) % sides
                # Outward normal check
                self.indices.extend((r0[k], r0[k1], r1[k1], r0[k], r1[k1], r1[k]))
        if cap0:
            z0, cy0, rx0, ry0 = stations[0]
            ic = self._add_v((0.0, cy0, z0), (0.0, 0.0, -1.0), mat, rgb, openness * 0.85)
            cr = [self._add_v((rx0 * math.cos(2 * math.pi * k / sides), cy0 + ry0 * math.sin(2 * math.pi * k / sides), z0),
                              (0.0, 0.0, -1.0), mat, rgb, openness * 0.85) for k in range(sides)]
            for k in range(sides):
                self.indices.extend((ic, cr[(k + 1) % sides], cr[k]))
        if cap1:
            z1, cy1, rx1, ry1 = stations[-1]
            ic = self._add_v((0.0, cy1, z1), (0.0, 0.0, 1.0), mat, rgb, openness * 0.85)
            cr = [self._add_v((rx1 * math.cos(2 * math.pi * k / sides), cy1 + ry1 * math.sin(2 * math.pi * k / sides), z1),
                              (0.0, 0.0, 1.0), mat, rgb, openness * 0.85) for k in range(sides)]
            for k in range(sides):
                self.indices.extend((ic, cr[k], cr[(k + 1) % sides]))

    def wheel_x(
        self,
        cx: float,
        cy: float,
        cz: float,
        radius: float,
        width: float,
        side: float,
        sides: int,
        detailed: bool = True,
    ) -> None:
        """Heavy truck tyre (dark carbon rubber) + recessed steel wheel rim & hub cap."""
        tyre_c = (0.018, 0.019, 0.021)
        rim_c = (0.18, 0.20, 0.22)
        hub_c = (0.10, 0.11, 0.12)
        hw = width * 0.5
        rim_r = radius * 0.54
        # Smooth tyre tread + shoulder bevel rings
        prof = [
            (cx - hw * 0.90, rim_r),
            (cx - hw,        radius * 0.82),
            (cx - hw * 0.86, radius),
            (cx + hw * 0.86, radius),
            (cx + hw,        radius * 0.82),
            (cx + hw * 0.90, rim_r),
        ]
        rings = []
        for x, r in prof:
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                ca, sa = math.cos(a), math.sin(a)
                ring.append(self._add_v((x, cy + r * sa, cz + r * ca), (0.0, sa, ca), MAT_CONCRETE, tyre_c, 0.68))
            rings.append(ring)
        for i in range(len(rings) - 1):
            r0, r1 = rings[i], rings[i + 1]
            for k in range(sides):
                k1 = (k + 1) % sides
                self.indices.extend((r0[k], r1[k1], r0[k1], r0[k], r1[k], r1[k1]))
        # Steel wheel disc & protruding axle hub cap on outboard side
        for s_face in (-1.0, 1.0):
            fx = cx + s_face * hw * 0.84
            ic = self._add_v((fx, cy, cz), (s_face, 0.0, 0.0), MAT_METAL, rim_c, 0.78)
            cr = [self._add_v((fx, cy + rim_r * math.sin(2 * math.pi * k / sides), cz + rim_r * math.cos(2 * math.pi * k / sides)),
                              (s_face, 0.0, 0.0), MAT_METAL, rim_c, 0.78) for k in range(sides)]
            for k in range(sides):
                k1 = (k + 1) % sides
                if s_face > 0:
                    self.indices.extend((ic, cr[k1], cr[k]))
                else:
                    self.indices.extend((ic, cr[k], cr[k1]))
        if detailed:
            # Central axle hub cap + dark recessed lug ring
            hx = cx + side * hw * 0.90
            self.box((min(hx, hx + side * 0.07), cy - 0.11, cz - 0.11),
                     (max(hx, hx + side * 0.07), cy + 0.11, cz + 0.11), MAT_METAL, hub_c, 0.82)

    def pack_bytes(self) -> tuple[bytes, int, list[int]]:
        out = bytearray()
        for x, y, z, nx, ny, nz, m, rgb, op in self.verts:
            b = lambda v: max(0, min(255, round(v * 255.0)))
            out += struct.pack(
                "<3f4b4B",
                x, y, z,
                max(-127, min(127, round(nx * 127.0))),
                max(-127, min(127, round(ny * 127.0))),
                max(-127, min(127, round(nz * 127.0))),
                m,
                b(max(0.0, rgb[0]) ** 0.5),
                b(max(0.0, rgb[1]) ** 0.5),
                b(max(0.0, rgb[2]) ** 0.5),
                b(op),
            )
        return bytes(out), len(self.verts), self.indices


def build_fuel_truck(near: bool) -> SceneryMesh:
    """Build detailed airfield fuel truck (`near` ~3,200 tris, `far` ~240 tris)."""
    m = SceneryMesh()

    # Palette (linear RGB — authentic warm olive-cream airfield fuel bowser against Alaska snow!)
    CREAM = (0.32, 0.34, 0.27)
    CREAM_DK = (0.22, 0.24, 0.19)
    TANK_ALU = (0.35, 0.37, 0.33)
    TANK_BAND = (0.23, 0.25, 0.22)
    STEEL = (0.22, 0.24, 0.26)
    CHROME = (0.48, 0.50, 0.53)
    CHASSIS = (0.045, 0.048, 0.052)
    DARK_TRIM = (0.030, 0.032, 0.036)
    GLASS_TINT = (0.055, 0.090, 0.115)
    WALKWAY = (0.085, 0.088, 0.092)
    RED = (0.56, 0.035, 0.025)
    WHITE = (0.76, 0.78, 0.78)
    AMBER = (0.82, 0.36, 0.015)
    HEADLAMP = (0.78, 0.76, 0.68)

    # ---- 1. Chassis frame rails, axles & mudflaps ----
    m.box((-0.62, 0.54, -4.62), (0.62, 0.86, 4.66), MAT_METAL, CHASSIS, 0.45)
    if near:
        for s in (-1.0, 1.0):
            # Side underbody fuel/air tanks & battery box between cab and rear wheels
            m.box((s * 0.78 - 0.16, 0.42, 0.20), (s * 0.78 + 0.16, 0.80, 1.55), MAT_METAL, STEEL, 0.68)
            # Rear mudflaps behind tandem rear wheels
            m.box((s * 1.02 - 0.28, 0.18, -4.28), (s * 1.02 + 0.28, 0.82, -4.22), MAT_CONCRETE, DARK_TRIM, 0.62)

    # ---- 2. Heavy-truck wheels (front steer + tandem rear duals, real dark rubber + steel rims!) ----
    if near:
        for s in (-1.0, 1.0):
            m.wheel_x(s * 1.12, 0.51, 3.36, 0.51, 0.30, s, 8, detailed=True)
            for rz in (-2.26, -3.52):
                m.wheel_x(s * 1.16, 0.51, rz, 0.51, 0.26, s, 8, detailed=True)
                m.wheel_x(s * 0.84, 0.51, rz, 0.51, 0.26, -s, 6, detailed=False)
    else:
        # Compact far-LOD dark wheel blocks (keeps far LOD <= 260 tris!)
        for s in (-1.0, 1.0):
            x0, x1 = (0.86, 1.28) if s > 0 else (-1.28, -0.86)
            m.box((x0, 0.0, 2.86), (x1, 0.98, 3.86), MAT_CONCRETE, (0.025, 0.026, 0.028), 0.65)
            m.box((x0, 0.0, -4.02), (x1, 0.98, -1.76), MAT_CONCRETE, (0.025, 0.026, 0.028), 0.65)

    # ---- 3. Sculpted Conventional Cab & Long Sloped Bonnet (Z = +1.18 .. +4.76) ----
    # Lower cab + hood body profile (closed prism)
    cab_prof = [
        (0.84, 1.18), (2.72, 1.18), (2.74, 2.52), (2.66, 2.74),
        (1.84, 3.06), (1.72, 4.46), (1.58, 4.70), (0.84, 4.74),
    ]
    m.prism_z(cab_prof, -1.16, 1.16, MAT_METAL, CREAM, 0.94)

    # Flared front wheel fenders + wheel-well skirts
    if near:
        for s in (-1.0, 1.0):
            x0, x1 = (0.98, 1.34) if s > 0 else (-1.34, -0.98)
            m.box((x0, 1.10, 2.66), (x1, 1.30, 4.58), MAT_METAL, CREAM_DK, 0.88)
            m.box((x0, 0.86, 2.58), (x1, 1.12, 2.76), MAT_METAL, CREAM_DK, 0.78)
            m.box((x0, 0.86, 4.02), (x1, 1.24, 4.62), MAT_METAL, CREAM_DK, 0.84)

    # Heavy steel front bumper, recessed tow hooks, fog lamps, slatted radiator grille & headlamps!
    m.box((-1.32, 0.42, 4.64), (1.32, 0.84, 4.84), MAT_METAL, CHROME if near else STEEL, 0.86)
    m.box((-0.74, 0.92, 4.70), (0.74, 1.60, 4.77), MAT_METAL, DARK_TRIM, 0.85)  # radiator opening
    if near:
        # Chrome grille surround & 5 horizontal slats
        m.box((-0.78, 1.58, 4.72), (0.78, 1.64, 4.79), MAT_METAL, CHROME, 0.92)
        m.box((-0.78, 0.88, 4.72), (0.78, 0.94, 4.79), MAT_METAL, CHROME, 0.92)
        for k in range(5):
            gy = 1.00 + k * 0.12
            m.box((-0.72, gy, 4.75), (0.72, gy + 0.032, 4.79), MAT_METAL, CHROME, 0.90)
        # Headlamps + amber turn signal lenses + bumper fog lamps + tow hooks
        for s in (-1.0, 1.0):
            hx = s * 1.04
            m.box((hx - 0.18, 0.98, 4.64), (hx + 0.18, 1.22, 4.73), MAT_METAL, DARK_TRIM, 0.85)
            m.box((hx - 0.14, 1.02, 4.71), (hx + 0.14, 1.18, 4.75), MAT_GLASS, HEADLAMP, 0.96)
            m.box((hx - 0.14, 1.22, 4.68), (hx + 0.14, 1.30, 4.74), MAT_GLASS, AMBER, 0.94)
            # Bumper fog lamp & tow hook
            m.box((s * 0.88 - 0.09, 0.56, 4.82), (s * 0.88 + 0.09, 0.68, 4.86), MAT_GLASS, HEADLAMP, 0.92)
            m.box((s * 0.44 - 0.04, 0.48, 4.82), (s * 0.44 + 0.04, 0.62, 4.89), MAT_METAL, CHASSIS, 0.78)

    # Real recessed tinted cab windows (`MAT_GLASS`) with black rubber seals, pillars & wipers!
    # 1. Front windscreen (sloped between Z=3.06/Y=1.86 and Z=2.76/Y=2.62)
    m.quad((-1.04, 1.90, 3.07), (1.04, 1.90, 3.07), (1.00, 2.58, 2.79), (-1.00, 2.58, 2.79),
           MAT_CONCRETE, DARK_TRIM, 0.90, (0.0, 0.35, 0.93))
    m.quad((-0.98, 1.94, 3.08), (0.98, 1.94, 3.08), (0.94, 2.54, 2.81), (-0.94, 2.54, 2.81),
           MAT_GLASS, GLASS_TINT, 0.96, (0.0, 0.35, 0.93))
    # 2. Side cab door windows (left & right) + black perimeter frames + rear cab window
    for s in (-1.0, 1.0):
        wx = s * 1.168
        wx_g = s * 1.175
        m.quad((wx, 1.84, 1.46), (wx, 1.84, 2.86), (wx, 2.56, 2.66), (wx, 2.56, 1.46),
               MAT_CONCRETE, DARK_TRIM, 0.88, (s, 0.0, 0.0))
        m.quad((wx_g, 1.89, 1.52), (wx_g, 1.89, 2.80), (wx_g, 2.51, 2.62), (wx_g, 2.51, 1.52),
               MAT_GLASS, GLASS_TINT, 0.95, (s, 0.0, 0.0))
        if near:
            # Vent-pane divider mullion & door shut gap + door handle
            m.box((s * 1.172 - 0.012, 1.88, 2.42), (s * 1.172 + 0.012, 2.52, 2.46), MAT_CONCRETE, DARK_TRIM, 0.88)
            m.box((s * 1.175 - 0.015, 1.50, 1.62), (s * 1.175 + 0.015, 1.56, 1.80), MAT_METAL, DARK_TRIM, 0.85)
    # Rear cab window
    m.quad((-0.78, 1.98, 1.17), (0.78, 1.98, 1.17), (0.78, 2.48, 1.17), (-0.78, 2.48, 1.17),
           MAT_GLASS, GLASS_TINT, 0.86, (0.0, 0.0, -1.0))

    if near:
        # Center windscreen mullion + twin wiper arms
        m.box((-0.025, 1.90, 2.78), (0.025, 2.58, 3.09), MAT_CONCRETE, DARK_TRIM, 0.90)
        for s in (-1.0, 1.0):
            m.box((s * 0.45 - 0.012, 1.94, 2.94), (s * 0.45 + 0.012, 2.38, 3.08), MAT_CONCRETE, DARK_TRIM, 0.88)
        # External West Coast mirrors on twin tubular brackets + perforated boarding steps + grab handles!
        for s in (-1.0, 1.0):
            # Upper & lower mirror brackets
            x_in, x_out = (1.16, 1.46) if s > 0 else (-1.46, -1.16)
            m.box((x_in, 2.44, 2.48), (x_out, 2.47, 2.51), MAT_METAL, CHROME, 0.92)
            m.box((x_in, 1.94, 2.48), (x_out, 1.97, 2.51), MAT_METAL, CHROME, 0.92)
            # Tall rectangular mirror housing + dark reflective glass face
            mx0, mx1 = (1.36, 1.47) if s > 0 else (-1.47, -1.36)
            m.box((mx0, 1.96, 2.42), (mx1, 2.44, 2.50), MAT_METAL, CHROME, 0.92)
            m.quad((mx0 + 0.01, 1.99, 2.415), (mx1 - 0.01, 1.99, 2.415),
                   (mx1 - 0.01, 2.41, 2.415), (mx0 + 0.01, 2.41, 2.415),
                   MAT_GLASS, GLASS_TINT, 0.95, (0.0, 0.0, -1.0))
            # Two perforated metal boarding steps under cab door + vertical grab handle!
            st_x0, st_x1 = (1.06, 1.28) if s > 0 else (-1.28, -1.06)
            m.box((st_x0, 0.44, 1.56), (st_x1, 0.50, 2.38), MAT_METAL, STEEL, 0.72)
            m.box((st_x0, 0.74, 1.62), (st_x1, 0.80, 2.34), MAT_METAL, STEEL, 0.78)
            gx0, gx1 = (1.16, 1.23) if s > 0 else (-1.23, -1.16)
            m.box((gx0, 1.32, 1.32), (gx1, 2.18, 1.36), MAT_METAL, CHROME, 0.90)

        # Cab roof sun visor + 5 amber clearance lamps + rotating amber roof beacon + chrome exhaust stack!
        m.box((-1.08, 2.56, 2.74), (1.08, 2.66, 2.94), MAT_METAL, CREAM_DK, 0.95)
        for lx in (-0.82, -0.34, 0.0, 0.34, 0.82):
            m.box((lx - 0.04, 2.68, 2.74), (lx + 0.04, 2.75, 2.82), MAT_GLASS, AMBER, 0.98)
        m.box((-0.11, 2.74, 1.88), (0.11, 2.82, 2.10), MAT_METAL, DARK_TRIM, 0.94)
        m.box((-0.09, 2.82, 1.90), (0.09, 3.04, 2.08), MAT_GLASS, AMBER, 0.98)
        # Vertical chrome exhaust stack behind right cab corner
        m.box((1.16, 0.84, 1.04), (1.28, 2.92, 1.16), MAT_METAL, CHROME, 0.90)

    # ---- 4. Elliptical Aviation Fuel Tank (Z = -4.56 .. +0.88) ----
    if near:
        t_sides = 12
        tank_st = [
            (-4.56, 1.96, 0.82, 0.56),
            (-4.38, 1.96, 1.22, 0.88),
            ( 0.70, 1.96, 1.22, 0.88),
            ( 0.88, 1.96, 0.82, 0.56),
        ]
        m.cylinder_z(tank_st, t_sides, MAT_METAL, TANK_ALU, 0.95, cap0=True, cap1=True)
        for sz in (-3.80, -2.00, -0.20):
            m.box((-0.94, 0.84, sz - 0.14), (0.94, 1.32, sz + 0.14), MAT_METAL, CHASSIS, 0.62)
    else:
        m.cylinder_z([(-4.54, 1.96, 1.20, 0.86), (0.86, 1.96, 1.20, 0.86)], 8, MAT_METAL, TANK_ALU, 0.95, cap0=True, cap1=True)

    if near:
        # 2 raised circumferential tank stiffening bands
        for bz in (-3.20, -0.45):
            m.cylinder_z([(bz - 0.05, 1.96, 1.245, 0.90), (bz + 0.05, 1.96, 1.245, 0.90)],
                         t_sides, MAT_METAL, TANK_BAND, 0.94, cap0=False, cap1=False)

        # ---- Top Non-Slip Walkway, 3 Fill Manhole Domes, Safety Handrails & Rear Ladder! ----
        m.box((-0.56, 2.82, -4.34), (0.56, 2.89, 0.64), MAT_CONCRETE, WALKWAY, 0.98)
        for mz in (-3.25, -1.85, -0.45):
            m.box((-0.24, 2.88, mz - 0.24), (0.24, 3.00, mz + 0.24), MAT_METAL, STEEL, 0.98)
        for s in (-1.0, 1.0):
            rx = s * 0.58
            # Top & mid safety guardrails along full walkway
            m.box((rx - 0.02, 3.02, -4.32), (rx + 0.02, 3.06, 0.62), MAT_METAL, CHROME, 0.98)
            for pz in (-4.28, -2.90, -1.50, -0.10, 0.58):
                m.box((rx - 0.02, 2.84, pz - 0.02), (rx + 0.02, 3.05, pz + 0.02), MAT_METAL, STEEL, 0.96)
        # Rear access ladder climbing from rear bumper to top walkway!
        for lx in (-0.24, 0.24):
            m.box((lx - 0.02, 0.72, -4.64), (lx + 0.02, 2.94, -4.58), MAT_METAL, STEEL, 0.86)
        for r_idx in range(6):
            ry = 0.98 + r_idx * 0.34
            m.box((-0.24, ry, -4.64), (0.24, ry + 0.03, -4.60), MAT_METAL, STEEL, 0.88)

        # ---- Side & Rear Hose / Pumping Cabinets + Fire Extinguisher + Hazard Diamonds! ----
        # Side hose/meter cabinet tucked below tank mid-flank (both sides)
        for s in (-1.0, 1.0):
            cx0, cx1 = (0.76, 1.24) if s > 0 else (-1.24, -0.76)
            m.box((cx0, 0.58, -1.52), (cx1, 1.38, 0.12), MAT_METAL, CREAM_DK, 0.84)
            # Recessed metallic roll-up shutter door with slats
            dx = s * 1.248
            m.quad((dx, 0.66, -1.42), (dx, 0.66, 0.02), (dx, 1.30, 0.02), (dx, 1.30, -1.42),
                   MAT_METAL, STEEL, 0.86, (s, 0.0, 0.0))
            for k in range(5):
                sy = 0.74 + k * 0.12
                m.box((s * 1.245 - 0.01, sy, -1.40), (s * 1.245 + 0.01, sy + 0.018, 0.00), MAT_METAL, DARK_TRIM, 0.82)
            # Red fire extinguisher cylinder mounted ahead of hose cabinet!
            fx = s * 1.18
            m.box((fx - 0.08, 0.62, 0.28), (fx + 0.08, 1.16, 0.44), MAT_METAL, RED, 0.88)
            # Red-orange FLAMMABLE hazard diamond placard on tank flank
            px = s * 1.236
            m.quad((px, 1.96, -2.96), (px, 1.72, -2.72), (px, 1.96, -2.48), (px, 2.20, -2.72),
                   MAT_METAL, RED, 0.94, (s, 0.0, 0.0))

        # Side skirt rails + RED-WHITE RETROREFLECTIVE CONSPICUITY TAPE along tank flanks & rear bumper!
        for s in (-1.0, 1.0):
            rx0, rx1 = (1.22, 1.28) if s > 0 else (-1.28, -1.22)
            for k in range(12):
                tz0 = -4.46 + k * 0.42
                tz1 = tz0 + 0.36
                col = RED if (k % 2 == 0) else WHITE
                m.box((rx0, 1.34, tz0), (rx1, 1.42, tz1), MAT_METAL, col, 0.96)

        # Heavy rear underride bumper + conspicuity tape + ruby tail/brake & amber turn lamps!
        m.box((-1.26, 0.48, -4.82), (1.26, 0.78, -4.56), MAT_METAL, STEEL, 0.80)
        for k in range(8):
            tx0 = -1.16 + k * 0.29
            tx1 = tx0 + 0.25
            col = RED if (k % 2 == 0) else WHITE
            m.box((tx0, 0.56, -4.835), (tx1, 0.64, -4.81), MAT_METAL, col, 0.95)
        for s in (-1.0, 1.0):
            m.box((s * 0.98 - 0.14, 0.82, -4.74), (s * 0.98 + 0.14, 0.96, -4.64), MAT_GLASS, RED, 0.92)
            m.box((s * 0.68 - 0.08, 0.82, -4.74), (s * 0.68 + 0.08, 0.96, -4.64), MAT_GLASS, AMBER, 0.92)
        # Rear hazard diamond on tank back cap
        m.quad((0.0, 1.96, -4.57), (0.24, 1.72, -4.57), (0.0, 1.48, -4.57), (-0.24, 1.72, -4.57),
               MAT_METAL, RED, 0.92, (0.0, 0.0, -1.0))

    return m


def patch_scenery_gws(scenery_path: Path) -> None:
    data = scenery_path.read_bytes()
    assert data[:8] == b"GWSCENE1", "unexpected scenery.gws header"
    items, corners, count, zero = struct.unpack_from("<4I", data, 8)
    v_off = 24 + items * 48
    i_off = v_off + corners * 20
    all_indices = struct.unpack_from(f"<{count}I", data, i_off)
    # Preserve the optional TREESHT1 baked conifer/broadleaf atlas trailer verbatim!
    trailer = data[i_off + count * 4:]

    near_m = build_fuel_truck(near=True)
    far_m = build_fuel_truck(near=False)
    n_bytes, n_verts, n_idx = near_m.pack_bytes()
    f_bytes, f_verts, f_idx = far_m.pack_bytes()
    print(f"[fuel_truck] built near={len(n_idx) // 3:,} tris ({n_verts:,} verts), "
          f"far={len(f_idx) // 3:,} tris ({f_verts:,} verts)")
    assert len(n_idx) // 3 <= 4994, f"near tris {len(n_idx) // 3} > 2x limit (4994)"
    assert len(f_idx) // 3 <= 296, f"far tris {len(f_idx) // 3} > 2x limit (296)"

    out_verts = bytearray()
    out_indices: list[int] = []
    out_table = bytearray()
    v_count = 0

    for i in range(items):
        raw_name, f0, n0, f1, n1 = struct.unpack_from("<32s4I", data, 24 + i * 48)
        nm = raw_name.rstrip(b"\0").decode()
        spans: list[int] = []
        if nm == "fuel_truck":
            print(f"[fuel_truck] replacing old near={n0 // 3} far={n1 // 3} tris in scenery.gws")
            for vbytes, nv, idx_list in ((n_bytes, n_verts, n_idx), (f_bytes, f_verts, f_idx)):
                spans.extend((len(out_indices), len(idx_list)))
                out_indices.extend(v_count + k for k in idx_list)
                out_verts.extend(vbytes)
                v_count += nv
        else:
            for first, n in ((f0, n0), (f1, n1)):
                used = all_indices[first:first + n]
                lo, hi = min(used), max(used) + 1
                block = data[v_off + lo * 20:v_off + hi * 20]
                spans.extend((len(out_indices), n))
                out_indices.extend(v_count + (k - lo) for k in used)
                out_verts.extend(block)
                v_count += (hi - lo)
        out_table.extend(struct.pack("<32s4I", nm.encode(), *spans))

    packed = (
        b"GWSCENE1"
        + struct.pack("<4I", items, v_count, len(out_indices), zero)
        + bytes(out_table)
        + bytes(out_verts)
        + struct.pack(f"<{len(out_indices)}I", *out_indices)
        + trailer
    )
    old_kb = len(data) / 1e3
    scenery_path.write_bytes(packed)
    print(f"[scenery.gws] {old_kb:.1f} kB -> {len(packed) / 1e3:.1f} kB (delta {(len(packed) - len(data)) / 1e3:+.1f} kB)")


if __name__ == "__main__":
    patch_scenery_gws(SCENERY_PATH)
