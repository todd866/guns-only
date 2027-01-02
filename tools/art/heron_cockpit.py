#!/usr/bin/env python3
"""Builds the rescue helicopter cockpit: heron_cockpit.glb, heron_cockpit_color.webp, heron_cockpit_detail.webp.

Run with NumPy and Pillow:
    /tmp/heron_venv/bin/python tools/art/heron_cockpit.py

Body-relative cockpit axes: +X right, +Y up, +Z forward, origin at pilot eye (0.61, 0.2235, 3.20) m in body axes.
Cabin centreline is CX = -0.61 m; co-pilot eye is at X = -1.22 m.
"""
import io
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parents[2] / "core/assets/models"
TEX = 2048
REACH = 6.5

# Cabin geometry constants (metres, relative to pilot eye at origin).
CX = -0.61          # aircraft centreline (pilot is +0.61 m right of centre)
CPX = -1.22         # co-pilot seat centreline
HALF_W = 1.09       # half interior width between door sills (2.18 m total)
XR = CX + HALF_W    # +0.48 m right inner wall
XL = CX - HALF_W    # -1.70 m left inner wall
FLOOR_Y = -1.06     # cockpit floorboards
SILL_Y = -0.56      # side door armrest / sill height
PANEL_TILT = math.radians(8.0)  # panel top leans forward 8 deg (matches dials.rs)
SIN_T, COS_T = math.sin(PANEL_TILT), math.cos(PANEL_TILT)

# Palette swatches in bottom-right 512x512 quadrant (16x16 grid of 32x32 cells).
# (r, g, b, rough, metal, ao)
SWATCHES = {
    "charcoal":     (40, 43, 46, 0.64, 0.14, 0.96),
    "panel_face":   (32, 35, 38, 0.58, 0.18, 0.95),
    "gunmetal":     (58, 63, 68, 0.44, 0.42, 0.95),
    "frame_dark":   (46, 50, 54, 0.54, 0.28, 0.94),
    "worn_edge":    (152, 156, 158, 0.28, 0.84, 0.98),
    "steel":        (172, 175, 178, 0.25, 0.90, 0.98),
    "rubber":       (26, 27, 29, 0.90, 0.00, 0.92),
    "black_matte":  (24, 26, 28, 0.80, 0.05, 0.94),
    "bezel":        (35, 38, 42, 0.48, 0.26, 0.96),
    "key_cap":      (50, 54, 58, 0.62, 0.06, 0.96),
    "olive_ext":    (62, 70, 56, 0.68, 0.06, 0.95),
    "olive_int":    (54, 60, 52, 0.78, 0.04, 0.94),
    "red_guard":    (168, 36, 30, 0.38, 0.08, 0.98),
    "red_led":      (220, 48, 32, 0.24, 0.00, 1.00),
    "amber_led":    (232, 156, 28, 0.24, 0.00, 1.00),
    "green_led":    (48, 210, 88, 0.24, 0.00, 1.00),
    "white_ink":    (226, 224, 214, 0.55, 0.00, 0.98),
    "needle":       (238, 236, 228, 0.46, 0.00, 1.00),
    "hazard_yel":   (212, 170, 34, 0.46, 0.02, 0.98),
    "green_suit":   (72, 82, 64, 0.88, 0.00, 0.94),
    "suit_dark":    (54, 62, 48, 0.90, 0.00, 0.90),
    "glove_back":   (78, 86, 68, 0.84, 0.00, 0.94),
    "glove_palm":   (108, 102, 92, 0.68, 0.00, 0.94),
    "helmet":       (86, 92, 82, 0.48, 0.08, 0.96),
    "helmet_trim":  (32, 34, 36, 0.72, 0.04, 0.94),
    "visor_dark":   (18, 24, 28, 0.09, 0.18, 0.98),
    "seat_cloth":   (44, 46, 48, 0.90, 0.00, 0.90),
    "webbing":      (108, 98, 76, 0.88, 0.00, 0.94),
    "boot_black":   (30, 30, 32, 0.62, 0.04, 0.92),
    "skin_tone":    (168, 126, 100, 0.76, 0.00, 0.96),
    "cable_grey":   (72, 76, 80, 0.70, 0.05, 0.92),
    "map_paper":    (208, 202, 184, 0.82, 0.00, 0.98),
    "sun_visor":    (20, 32, 24, 0.12, 0.08, 0.96),
}
SWATCH_NAMES = list(SWATCHES.keys())

# Atlas UV regions: (x, y, w, h) in pixels.
DIALS_UV = {
    "speed":   (16,  16, 224, 224),
    "height":  (256, 16, 224, 224),
    "climb":   (496, 16, 224, 224),
    "radar":   (736, 16, 224, 224),
    "torque":  (16,  256, 224, 224),
    "rotor":   (256, 256, 224, 224),
    "compass": (496, 256, 224, 224),
    "clock":   (736, 256, 224, 224),
}
BALL_UV     = (1024, 0,    512, 512)
CAP_UV      = (1536, 0,    512, 320)
EYEBROW_UV  = (1536, 320,  512, 192)
PEDESTAL_UV = (0,    512,  768, 512)
OVERHEAD_UV = (768,  512,  768, 512)
KNEE_UV     = (1536, 512,  256, 512)
MAP_UV      = (1792, 512,  256, 512)
GLARE_UV    = (0,    1024, 512, 512)
METAL_UV    = (512,  1024, 512, 512)
FLOOR_UV    = (1024, 1024, 512, 512)
QUILT_UV    = (1536, 1024, 512, 512)
SUIT_UV     = (0,    1536, 512, 512)
SEAT_UV     = (512,  1536, 512, 512)
NOSE_UV     = (1024, 1536, 512, 512)

MATERIALS = ["plain", "canopy_glass", "visor", "light_red", "light_green", "light_white"]


def v_sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def v_add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def v_scale(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def v_dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def v_cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def v_len(a):
    return math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])


def v_unit(a):
    n = v_len(a)
    return (a[0] / n, a[1] / n, a[2] / n) if n > 1e-12 else (0.0, 1.0, 0.0)


def v_lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def swatch_uv(name):
    i = SWATCH_NAMES.index(name)
    cx = 1536 + (i % 16) * 32 + 16
    cy = 1536 + (i // 16) * 32 + 16
    return (cx / TEX, cy / TEX)


def reg_uv(region, u, v):
    x, y, w, h = region
    u = max(0.0, min(1.0, u))
    v = max(0.0, min(1.0, v))
    return ((x + 2.0 + u * (w - 4.0)) / TEX, (y + 2.0 + v * (h - 4.0)) / TEX)


def panel_z(y):
    """Z coordinate of the main instrument panel face at height y (tilted back 8 deg)."""
    return 0.62 + (y + 0.425) * math.tan(PANEL_TILT)


def panel_pt(x, y, off=0.0):
    """Point on (or offset forward toward pilot from) the tilted panel plane.
    Positive `off` moves OUT of the panel toward the pilot (-Z, +Y normal)."""
    z = panel_z(y)
    return (x, y + off * SIN_T, z - off * COS_T)


PANEL_NORM = (0.0, SIN_T, -COS_T)
PANEL_UP = (0.0, COS_T, SIN_T)


class Part:
    """One glTF node with its own pivot and optional hinge metadata."""

    def __init__(self, name, pivot=(0.0, 0.0, 0.0), axis=None, limits=(0.0, 0.0),
                 axis2=None, limits2=(0.0, 0.0), is_screen=False):
        self.name = name
        self.pivot = pivot
        self.axis = axis
        self.limits = limits
        self.axis2 = axis2
        self.limits2 = limits2
        self.is_screen = is_screen
        self.lists = {}  # material -> (verts[(p,n,uv)], lookup, indices)

    def _add_v(self, p, n, uv, mat):
        verts, known, idx = self.lists.setdefault(mat, ([], {}, []))
        lp = v_sub(p, self.pivot)
        n = v_unit(n)
        key = (round(lp[0], 4), round(lp[1], 4), round(lp[2], 4),
               round(n[0], 3), round(n[1], 3), round(n[2], 3),
               round(uv[0], 4), round(uv[1], 4))
        vid = known.get(key)
        if vid is None:
            vid = len(verts)
            known[key] = vid
            verts.append((lp, n, uv))
        return vid

    def tri(self, a, b, c, mat="plain"):
        """Add triangle of (pos, normal, uv) oriented so (b-a)x(c-a) aligns with average normal."""
        n = v_cross(v_sub(b[0], a[0]), v_sub(c[0], a[0]))
        if v_dot(n, n) < 1e-16:
            return
        navg = v_add(v_add(a[1], b[1]), c[1])
        ia, ib, ic = self._add_v(*a, mat), self._add_v(*b, mat), self._add_v(*c, mat)
        if v_dot(n, navg) >= 0.0:
            self.lists[mat][2].extend((ia, ib, ic))
        else:
            self.lists[mat][2].extend((ia, ic, ib))

    def quad(self, pts, paint, toward=None, mat="plain", uvs=None, both=False):
        """Flat quad (or polygon) facing `toward` (or its natural normal if omitted)."""
        n = v_unit(v_cross(v_sub(pts[1], pts[0]), v_sub(pts[-1], pts[0])))
        if toward is not None and v_dot(n, toward) < 0.0:
            n = v_scale(n, -1.0)
        uv_list = uvs if uvs is not None else [swatch_uv(paint or "charcoal")] * len(pts)
        ways = (n, v_scale(n, -1.0)) if both else (n,)
        for w in ways:
            corners = [(pts[i], w, uv_list[i]) for i in range(len(pts))]
            for k in range(1, len(corners) - 1):
                self.tri(corners[0], corners[k], corners[k + 1], mat)

    def quad_region(self, pts, region, toward, mat="plain", uv_box=(0.0, 0.0, 1.0, 1.0), both=False):
        """Mapped quad onto an atlas region. pts = [TL, TR, BR, BL]."""
        u0, v0, u1, v1 = uv_box
        uvs = [reg_uv(region, u0, v0), reg_uv(region, u1, v0),
               reg_uv(region, u1, v1), reg_uv(region, u0, v1)]
        self.quad(pts, None, toward, mat=mat, uvs=uvs, both=both)

    def box(self, center, half, paint, mat="plain", axes=None, region=None):
        """Oriented box centred at `center` with half-extents `half=(hx,hy,hz)`."""
        if axes is None:
            ax, ay, az = (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)
        else:
            ax, ay, az = axes
        hx, hy, hz = half
        def pt(sx, sy, sz):
            return (
                center[0] + sx * hx * ax[0] + sy * hy * ay[0] + sz * hz * az[0],
                center[1] + sx * hx * ax[1] + sy * hy * ay[1] + sz * hz * az[1],
                center[2] + sx * hx * ax[2] + sy * hy * ay[2] + sz * hz * az[2],
            )
        faces = [
            (((-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)), az),
            (((-1, -1, -1), (-1, 1, -1), (1, 1, -1), (1, -1, -1)), v_scale(az, -1)),
            (((1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)), ax),
            (((-1, -1, -1), (-1, -1, 1), (-1, 1, 1), (-1, 1, -1)), v_scale(ax, -1)),
            (((-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)), ay),
            (((-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1)), v_scale(ay, -1)),
        ]
        for corners, n in faces:
            pts = [pt(*c) for c in corners]
            if region is not None:
                self.quad_region(pts, region, n, mat=mat)
            else:
                self.quad(pts, paint, n, mat=mat)

    def tube(self, a, b, r, paint, sides=8, r2=None, caps=True, mat="plain", region=None):
        """Cylindrical or tapered rod from `a` to `b`."""
        d = v_unit(v_sub(b, a))
        ref = (0.0, 1.0, 0.0) if abs(d[1]) < 0.92 else (1.0, 0.0, 0.0)
        u = v_unit(v_cross(d, ref))
        v = v_cross(d, u)
        r_end = r if r2 is None else r2
        rings = []
        for p, rad, vt in ((a, r, 0.0), (b, r_end, 1.0)):
            ring = []
            for i in range(sides):
                ang = i / sides * math.tau
                ca, sa = math.cos(ang), math.sin(ang)
                n = v_add(v_scale(u, ca), v_scale(v, sa))
                pos = v_add(p, v_scale(n, rad))
                uv = reg_uv(region, i / sides, vt) if region else swatch_uv(paint)
                ring.append((pos, n, uv))
            rings.append(ring)
        for i in range(sides):
            j = (i + 1) % sides
            self.tri(rings[0][i], rings[0][j], rings[1][j], mat)
            self.tri(rings[0][i], rings[1][j], rings[1][i], mat)
        if caps:
            c0 = [rings[0][i][0] for i in range(sides)]
            c1 = [rings[1][i][0] for i in range(sides)]
            self.quad(c0, paint, v_scale(d, -1.0), mat=mat)
            self.quad(c1, paint, d, mat=mat)

    def loft_tubes(self, pts, radii, paint, sides=10, caps=True, mat="plain", region=None):
        """Smooth multi-segment lofted tube (e.g. arms, curved stick shaft, cables, hoses)."""
        n_pts = len(pts)
        # Build parallel-transport frames
        tangents = []
        for i in range(n_pts):
            if i == 0:
                t = v_unit(v_sub(pts[1], pts[0]))
            elif i == n_pts - 1:
                t = v_unit(v_sub(pts[-1], pts[-2]))
            else:
                t = v_unit(v_sub(pts[i + 1], pts[i - 1]))
            tangents.append(t)
        ref = (0.0, 1.0, 0.0) if abs(tangents[0][1]) < 0.9 else (1.0, 0.0, 0.0)
        u = v_unit(v_cross(tangents[0], ref))
        v = v_cross(tangents[0], u)
        rings = []
        for i in range(n_pts):
            if i > 0:
                u = v_unit(v_sub(u, v_scale(tangents[i], v_dot(u, tangents[i]))))
                v = v_cross(tangents[i], u)
            r = radii[i]
            vt = i / max(n_pts - 1, 1)
            ring = []
            for k in range(sides):
                ang = k / sides * math.tau
                ca, sa = math.cos(ang), math.sin(ang)
                if isinstance(r, tuple):
                    rx, ry = r
                    pos = v_add(pts[i], v_add(v_scale(u, ca * rx), v_scale(v, sa * ry)))
                    n = v_unit(v_add(v_scale(u, ca / max(rx, 1e-4)), v_scale(v, sa / max(ry, 1e-4))))
                else:
                    n = v_add(v_scale(u, ca), v_scale(v, sa))
                    pos = v_add(pts[i], v_scale(n, r))
                uv = reg_uv(region, k / sides, vt) if region else swatch_uv(paint)
                ring.append((pos, n, uv))
            rings.append(ring)
        for i in range(n_pts - 1):
            for k in range(sides):
                m = (k + 1) % sides
                self.tri(rings[i][k], rings[i][m], rings[i + 1][m], mat)
                self.tri(rings[i][k], rings[i + 1][m], rings[i + 1][k], mat)
        if caps:
            self.quad([rings[0][k][0] for k in range(sides)], paint, v_scale(tangents[0], -1.0), mat=mat)
            self.quad([rings[-1][k][0] for k in range(sides)], paint, tangents[-1], mat=mat)

    def screw(self, pos, normal, r=0.0042):
        """Raised pan-head steel screw with dark central slot."""
        n = v_unit(normal)
        p2 = v_add(pos, v_scale(n, 0.0022))
        self.tube(pos, p2, r, "steel", sides=6, caps=True)
        p3 = v_add(p2, v_scale(n, 0.0008))
        self.tube(p2, p3, r * 0.42, "rubber", sides=5, caps=True)

    def toggle_switch(self, pos, normal, up_vec, tilt=0.35, guarded=False):
        """3D aerospace toggle switch with hex nut base and metallic bat."""
        n = v_unit(normal)
        u = v_unit(v_sub(up_vec, v_scale(n, v_dot(up_vec, n))))
        s = v_cross(n, u)
        self.tube(pos, v_add(pos, v_scale(n, 0.006)), 0.0055, "steel", sides=6, caps=True)
        bat_dir = v_unit(v_add(n, v_scale(u, tilt)))
        tip = v_add(v_add(pos, v_scale(n, 0.005)), v_scale(bat_dir, 0.017))
        self.tube(v_add(pos, v_scale(n, 0.005)), tip, 0.0022, "worn_edge", sides=5, r2=0.0032, caps=True)
        if guarded:
            gc = v_add(pos, v_add(v_scale(n, 0.013), v_scale(u, 0.002)))
            self.box(gc, (0.007, 0.011, 0.011), "red_guard", axes=(s, u, n))

    def rotary_knob(self, pos, normal, r=0.011, h=0.014, paint="rubber"):
        """3D knurled rotary knob with white index stripe."""
        n = v_unit(normal)
        top = v_add(pos, v_scale(n, h))
        self.tube(pos, top, r, paint, sides=10, r2=r * 0.92, caps=True)
        ref = (0.0, 1.0, 0.0) if abs(n[1]) < 0.9 else (1.0, 0.0, 0.0)
        u = v_unit(v_cross(n, ref))
        s = v_cross(n, u)
        self.box(v_add(top, v_scale(u, r * 0.35)), (0.0014, r * 0.45, 0.0014), "white_ink", axes=(s, u, n))

    def sphere(self, center, radii, paint, stacks=10, slices=14, mat="plain", uv_fn=None):
        """Ellipsoid / sphere with smooth normals."""
        rx, ry, rz = radii if isinstance(radii, tuple) else (radii, radii, radii)
        grid = []
        for i in range(stacks + 1):
            phi = math.pi * i / stacks
            sp, cp = math.sin(phi), math.cos(phi)
            row = []
            for j in range(slices + 1):
                th = math.tau * j / slices
                st, ct = math.sin(th), math.cos(th)
                dx, dy, dz = sp * ct, cp, sp * st
                p = (center[0] + rx * dx, center[1] + ry * dy, center[2] + rz * dz)
                n = v_unit((dx / max(rx, 1e-4), dy / max(ry, 1e-4), dz / max(rz, 1e-4)))
                uv = uv_fn(i / stacks, j / slices, (dx, dy, dz)) if uv_fn else swatch_uv(paint)
                row.append((p, n, uv))
            grid.append(row)
        for i in range(stacks):
            for j in range(slices):
                if i > 0:
                    self.tri(grid[i][j], grid[i + 1][j], grid[i][j + 1], mat)
                if i < stacks - 1:
                    self.tri(grid[i][j + 1], grid[i + 1][j], grid[i + 1][j + 1], mat)


# ==============================================================================
# 1. TEXTURE GENERATION (2048x2048 color + detail with normal, AO, metalness)
# ==============================================================================

def _font(size):
    for cand in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf",
    ):
        if Path(cand).exists():
            return ImageFont.truetype(cand, size)
    return ImageFont.load_default()


def draw_dial(draw, name):
    """Draw crisp mechanical standby flight instrument matching guns-render/src/jets/dials.rs."""
    x, y, w, h = DIALS_UV[name]
    cx, cy, r = x + w * 0.5, y + h * 0.5, w * 0.48
    draw.rectangle((x, y, x + w, y + h), fill=(18, 20, 22, 165))
    draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(13, 15, 17, 150), outline=(48, 52, 56, 140), width=3)
    white = (232, 230, 218, 170)
    green = (46, 185, 76, 165)
    amber = (224, 156, 28, 165)
    red = (212, 46, 34, 165)

    def tick(deg, a, b, width=3, col=white):
        rad = math.radians(deg)
        s, c = math.sin(rad), -math.cos(rad)
        draw.line((cx + a * r * s, cy + a * r * c, cx + b * r * s, cy + b * r * c), fill=col, width=width)

    def label(deg, rad_f, txt, sz=18, col=white):
        rad = math.radians(deg)
        s, c = math.sin(rad), -math.cos(rad)
        draw.text((cx + rad_f * r * s, cy + rad_f * r * c), txt, font=_font(sz), fill=col, anchor="mm")

    def arc(a_deg, b_deg, rad_f, col, width=7):
        draw.arc((cx - rad_f * r, cy - rad_f * r, cx + rad_f * r, cy + rad_f * r),
                 a_deg - 90, b_deg - 90, fill=col, width=width)

    if name == "speed":
        # dials.rs: cas_kt * 1.5 deg (0..200 kt -> 0..300 deg)
        arc(40 * 1.5, 150 * 1.5, 0.90, green, 7)
        arc(150 * 1.5, 170 * 1.5, 0.90, amber, 7)
        tick(170 * 1.5, 0.76, 0.96, 5, red)
        for kt in range(0, 210, 10):
            major = (kt % 20 == 0)
            tick(kt * 1.5, 0.74 if major else 0.82, 0.94, 3 if major else 2)
            if kt % 40 == 0:
                label(kt * 1.5, 0.56, str(kt // 10), 20)
        label(180, 0.34, "KNOTS x10", 12, (190, 194, 196, 170))
    elif name == "height":
        # dials.rs: feet * 0.36 deg (1 turn / 1000 ft)
        for k in range(50):
            major = (k % 5 == 0)
            tick(k * 7.2, 0.76 if major else 0.84, 0.95, 3 if major else 1)
        for k in range(10):
            label(k * 36, 0.60, str(k), 22)
        draw.rectangle((cx + 16, cy - 11, cx + 52, cy + 11), fill=(26, 28, 30, 160), outline=white, width=1)
        draw.text((cx + 34, cy), "29.92", font=_font(11), fill=white, anchor="mm")
        label(0, 0.30, "ALT", 14)
        label(180, 0.34, "100 FT", 12, (190, 194, 196, 170))
    elif name == "climb":
        # dials.rs: -90 + (climb_fpm * 0.040).clamp(-125, 125)
        for fpm in range(-3000, 3001, 500):
            ang = -90.0 + fpm * 0.040
            major = (fpm % 1000 == 0)
            tick(ang, 0.74 if major else 0.82, 0.94, 3 if major else 2)
            if major:
                label(ang, 0.56, str(abs(fpm) // 1000), 19)
        label(90, 0.36, "VSI", 14)
        label(90, 0.14, "UP", 11)
        label(270, 0.22, "DN", 11)
    elif name == "radar":
        # dials.rs: agl_ft * 0.6 deg (0..500 ft -> 0..300 deg)
        arc(0, 60, 0.90, amber, 6)
        for ft in range(0, 501, 25):
            major = (ft % 50 == 0)
            tick(ft * 0.6, 0.76 if major else 0.84, 0.94, 3 if major else 2)
            if ft % 100 == 0:
                label(ft * 0.6, 0.56, str(ft), 17)
        label(180, 0.34, "RAD ALT", 13)
    elif name == "torque":
        # dials.rs: power * 200 deg (0..1.4 -> 0..280 deg)
        arc(0, 190, 0.90, green, 7)
        arc(190, 220, 0.90, amber, 7)
        tick(220, 0.74, 0.96, 5, red)
        for pct in range(0, 141, 10):
            major = (pct % 20 == 0)
            tick(pct * 2.0, 0.75 if major else 0.83, 0.94, 3 if major else 2)
            if major:
                label(pct * 2.0, 0.55, str(pct // 10), 19)
        label(180, 0.32, "TRQ %", 14)
    elif name == "rotor":
        # dials.rs: (spin/FULL) * 200 deg (100% -> 200 deg)
        arc(190, 210, 0.90, green, 8)
        arc(170, 190, 0.90, amber, 6)
        arc(210, 226, 0.90, amber, 6)
        tick(170, 0.74, 0.96, 4, red)
        tick(226, 0.74, 0.96, 4, red)
        for pct in range(0, 131, 10):
            major = (pct % 20 == 0)
            tick(pct * 2.0, 0.75 if major else 0.83, 0.94, 3 if major else 2)
            if pct in (20, 40, 60, 80, 100, 120):
                label(pct * 2.0, 0.55, str(pct // 10), 18)
        label(180, 0.32, "NR %", 14)
    elif name == "compass":
        for deg in range(0, 360, 5):
            major = (deg % 10 == 0)
            tick(deg, 0.78 if major else 0.86, 0.96, 3 if major else 1)
        cards = {0: "N", 30: "3", 60: "6", 90: "E", 120: "12", 150: "15",
                 180: "S", 210: "21", 240: "24", 270: "W", 300: "30", 330: "33"}
        for deg, txt in cards.items():
            label(deg, 0.62, txt, 19 if txt.isalpha() else 16, amber if txt == "N" else white)
        # Aircraft index cross in centre
        draw.line((cx, cy - 22, cx, cy + 22), fill=amber, width=3)
        draw.line((cx - 18, cy - 4, cx + 18, cy - 4), fill=amber, width=3)
        draw.line((cx - 8, cy + 14, cx + 8, cy + 14), fill=amber, width=2)
    elif name == "clock":
        for k in range(12):
            tick(k * 30, 0.78, 0.94, 3)
            if k % 3 == 0:
                label(k * 30, 0.60, str(12 if k == 0 else k), 17)
        draw.line((cx, cy, cx, cy - 48), fill=white, width=3)
        draw.line((cx, cy, cx + 32, cy + 12), fill=white, width=4)
        label(180, 0.32, "UTC", 12)


def build_textures():
    """Generate 2048x2048 color + detail (normal, AO, metalness) WebP textures."""
    rng = np.random.default_rng(77)
    color = Image.new("RGBA", (TEX, TEX), (38, 41, 44, 168))
    cd = ImageDraw.Draw(color)

    # Normal/AO/Metal canvas: R=128, G=128 (flat), B=244 (AO), A=0 (non-metal)
    detail_arr = np.zeros((TEX, TEX, 4), dtype=np.uint8)
    detail_arr[:, :, 0] = 128
    detail_arr[:, :, 1] = 128
    detail_arr[:, :, 2] = 244
    detail_arr[:, :, 3] = 0

    # 1. Standby dials
    for dname in DIALS_UV:
        draw_dial(cd, dname)

    # 2. Attitude ball texture (1024..1536, 0..512)
    bx, by, bw, bh = BALL_UV
    mid_y = by + bh // 2
    cd.rectangle((bx, by, bx + bw, mid_y), fill=(36, 110, 178, 128))
    cd.rectangle((bx, mid_y, bx + bw, by + bh), fill=(116, 68, 34, 136))
    cd.line((bx, mid_y, bx + bw, mid_y), fill=(238, 236, 224, 150), width=5)
    for deg in (-60, -40, -20, -10, 10, 20, 40, 60):
        yy = mid_y - int(deg / 90.0 * (bh * 0.45))
        span = 68 if abs(deg) % 20 == 0 else 34
        cd.line((bx + bw // 2 - span, yy, bx + bw // 2 + span, yy), fill=(232, 230, 218, 155), width=3)
        if abs(deg) % 20 == 0:
            cd.text((bx + bw // 2 - span - 24, yy), str(abs(deg)), font=_font(16), fill=(232, 230, 218, 155), anchor="mm")
            cd.text((bx + bw // 2 + span + 24, yy), str(abs(deg)), font=_font(16), fill=(232, 230, 218, 155), anchor="mm")

    # 3. Caution / Advisory Panel (CAP) (1536..2048, 0..320)
    cx0, cy0, cw, ch = CAP_UV
    cd.rectangle((cx0, cy0, cx0 + cw, cy0 + ch), fill=(20, 22, 24, 176))
    cap_labels = [
        ("FUEL LOW", 0), ("OIL PRESS", 0), ("XMSN TEMP", 0), ("GEN 1", 0),
        ("GEN 2", 0),    ("HYD 1 OK", 1),  ("HYD 2 OK", 1),  ("BOOST ON", 1),
        ("ANTI ICE", 0), ("PITOT HT", 1),  ("APU ON", 1),    ("SAS 1 ON", 1),
        ("SAS 2 ON", 1), ("TRIM ON", 1),   ("HOIST ARM", 2), ("PARK BRK", 0),
        ("ENG 1", 0),    ("ENG 2", 0),     ("TAIL RTR", 0),  ("CHIP DET", 0),
        ("CABIN DR", 0), ("CARGO HK", 0),  ("IFF", 1),       ("BATT LOW", 0),
    ]
    cols, rows = 4, 6
    tw, th = (cw - 24) // cols, (ch - 24) // rows
    for idx, (txt, state) in enumerate(cap_labels):
        r, c = divmod(idx, cols)
        x0 = cx0 + 12 + c * tw + 3
        y0 = cy0 + 12 + r * th + 3
        x1, y1 = x0 + tw - 6, y0 + th - 6
        bg = (24, 28, 28, 160) if state == 0 else ((20, 56, 32, 130) if state == 1 else (66, 46, 16, 130))
        fg = (108, 114, 116, 165) if state == 0 else ((84, 232, 116, 145) if state == 1 else (240, 176, 42, 145))
        cd.rounded_rectangle((x0, y0, x1, y1), 4, fill=bg, outline=(52, 56, 60, 160), width=2)
        cd.text(((x0 + x1) // 2, (y0 + y1) // 2), txt, font=_font(14), fill=fg, anchor="mm")

    # 4. Eyebrow Master Warning / Caution Panel (1536..2048, 320..512)
    # Physical strip is ~10:1 wide, so draw bold tall single-line legends that read razor sharp!
    ex0, ey0, ew, eh = EYEBROW_UV
    cd.rectangle((ex0, ey0, ex0 + ew, ey0 + eh), fill=(18, 20, 22, 175))
    eyebrows = [
        ("WARN",  (118, 24, 20, 136), (248, 128, 108, 144)),
        ("CAUT",  (112, 74, 16, 136), (252, 204, 72, 144)),
        ("ENG 1", (38, 24, 24, 155),  (164, 96, 86, 160)),
        ("ENG 2", (38, 24, 24, 155),  (164, 96, 86, 160)),
        ("RPM",   (42, 32, 20, 155),  (178, 138, 76, 160)),
        ("FIRE",  (124, 26, 22, 136), (248, 134, 108, 144)),
    ]
    bw_e = (ew - 16) // len(eyebrows)
    for i, (txt, bg, fg) in enumerate(eyebrows):
        x0 = ex0 + 8 + i * bw_e + 3
        x1 = x0 + bw_e - 6
        cd.rounded_rectangle((x0, ey0 + 14, x1, ey0 + eh - 14), 6, fill=bg, outline=(74, 78, 84, 160), width=3)
        # Render slightly taller text by stretching onto a crisp temporary layer so 10:1 strip keeps natural glyph proportions!
        tmp = Image.new("RGBA", (bw_e - 6, 48), (0, 0, 0, 0))
        td = ImageDraw.Draw(tmp)
        td.text(((bw_e - 6) // 2, 24), txt, font=_font(22), fill=fg, anchor="mm")
        stretched = tmp.resize((bw_e - 6, eh - 28), Image.Resampling.BICUBIC)
        color.alpha_composite(stretched, (x0, ey0 + 14))

    # 5. Centre Pedestal Radio & Avionics Faceplates (0..768, 512..1024)
    # Physical console is 0.36 m wide x 1.20 m long (aspect 0.30). Draw 2 columns of 3 crisp stacked radios with
    # pre-compensated aspect ratio so every letter and frequency reads with true 1:1 proportions!
    px0, py0, pw, ph = PEDESTAL_UV
    cd.rectangle((px0, py0, px0 + pw, py0 + ph), fill=(26, 29, 32, 174))
    ped_img = Image.new("RGBA", (360, 1024), (26, 29, 32, 174))
    pd = ImageDraw.Draw(ped_img)
    radios = [
        ("UHF COMM 1",  "243.000", "GUARD", (242, 168, 38, 152)),
        ("VHF COMM 2",  "121.500", "TWR",   (242, 168, 38, 152)),
        ("FM RESCUE",   "42.850",  "SAR",   (72, 228, 114, 152)),
        ("TACAN / NAV", "114.30",  "ANC",   (72, 228, 114, 152)),
        ("AFCS / SAS",  "SAS 1+2", "TRIM",  (72, 228, 114, 152)),
        ("HOIST CTRL",  "ARMED",   "250FT", (242, 168, 38, 152)),
        ("ICS / AUDIO", "HOT MIC", "ALL",   (216, 220, 212, 158)),
        ("XPDR / IFF",  "1200",    "ALT",   (72, 228, 114, 152)),
    ]
    rh = (1024 - 16) // len(radios)
    for idx, (title, freq, tag, col) in enumerate(radios):
        y0 = 8 + idx * rh + 4
        y1 = y0 + rh - 8
        pd.rounded_rectangle((10, y0, 350, y1), 6, fill=(32, 35, 39, 170), outline=(74, 78, 84, 160), width=2)
        pd.text((22, y0 + 20), title, font=_font(20), fill=(216, 218, 214, 168), anchor="lm")
        pd.text((338, y0 + 20), tag, font=_font(16), fill=(156, 164, 168, 168), anchor="rm")
        pd.rounded_rectangle((22, y0 + 38, 226, y1 - 14), 4, fill=(11, 14, 16, 140), outline=(62, 68, 72, 160), width=2)
        pd.text((124, (y0 + 38 + y1 - 14) // 2), freq, font=_font(30), fill=col, anchor="mm")
        for kx in (264, 316):
            ky = (y0 + 38 + y1 - 14) // 2
            pd.ellipse((kx - 16, ky - 16, kx + 16, ky + 16), outline=(148, 152, 156, 160), width=2)
        for fx in (16, 344):
            for fy in (y0 + 7, y1 - 7):
                pd.ellipse((fx - 3, fy - 3, fx + 3, fy + 3), fill=(162, 166, 170, 110))
    color.paste(ped_img.resize((pw, ph), Image.Resampling.BICUBIC), (px0, py0))

    # 6. Overhead Console Switch & Circuit-Breaker Faceplates (768..1536, 512..1024)
    # Physical overhead is 0.62 m wide x 1.03 m long, viewed from below (flip V so text reads upright looking up!).
    ox0, oy0, ow, oh = OVERHEAD_UV
    ov_img = Image.new("RGBA", (620, 1024), (24, 27, 30, 174))
    od = ImageDraw.Draw(ov_img)
    ov_blocks = [
        ("ENG 1 / 2  FUEL & PCL", 0, 0, 2, 1),
        ("APU / GEN / BATT",      0, 1, 1, 1),
        ("ANTI-ICE / PITOT",      1, 1, 1, 1),
        ("WIPER / WASH",          0, 2, 1, 1),
        ("EXTERIOR LIGHTS",       1, 2, 1, 1),
        ("COCKPIT FLOOD / NVG",   0, 3, 1, 1),
        ("CIRCUIT BREAKERS",      1, 3, 1, 1),
    ]
    bw_o, bh_o = (620 - 20) // 2, (1024 - 20) // 4
    for title, c_i, r_i, cs, rs in ov_blocks:
        x0 = 10 + c_i * bw_o + 5
        y0 = 10 + r_i * bh_o + 5
        x1 = x0 + cs * bw_o - 10
        y1 = y0 + rs * bh_o - 10
        od.rounded_rectangle((x0, y0, x1, y1), 5, fill=(30, 34, 38, 172), outline=(88, 94, 98, 160), width=2)
        od.text(((x0 + x1) // 2, y0 + 24), title, font=_font(20), fill=(224, 224, 214, 168), anchor="mm")
        od.line((x0 + 14, y0 + 42, x1 - 14, y0 + 42), fill=(120, 126, 130, 160), width=2)
        n_sw = 4 * cs
        for k in range(n_sw):
            sx = int(x0 + 36 + k * (x1 - x0 - 72) / max(n_sw - 1, 1))
            sy = (y0 + 52 + y1 - 16) // 2
            od.ellipse((sx - 10, sy - 10, sx + 10, sy + 10), fill=(18, 20, 22, 160), outline=(144, 148, 152, 150), width=2)
            od.text((sx, sy - 26), "ON", font=_font(13), fill=(192, 196, 190, 165), anchor="mm")
            od.text((sx, sy + 26), "OFF", font=_font(13), fill=(154, 158, 156, 165), anchor="mm")
    # Flip vertically so when pilot tilts head UP (+pitch) looking at ceiling, text reads upright!
    color.paste(ov_img.transpose(Image.Transpose.FLIP_TOP_BOTTOM).resize((ow, oh), Image.Resampling.BICUBIC), (ox0, oy0))

    # 7. Kneeboard Checklist (1536..1792, 512..1024)
    kx0, ky0, kw, kh = KNEE_UV
    cd.rectangle((kx0, ky0, kx0 + kw, ky0 + kh), fill=(214, 208, 192, 208))
    cd.rectangle((kx0 + 10, ky0 + 10, kx0 + kw - 10, ky0 + 44), fill=(32, 46, 62, 196))
    cd.text((kx0 + kw // 2, ky0 + 27), "HERON  SAR  CARD", font=_font(18), fill=(238, 234, 218, 196), anchor="mm")
    lines = [
        "1. NR 100%  GREEN",
        "2. TRQ < 100% CONT",
        "3. SAS 1+2  ENGAGED",
        "4. HOIST    ARMED",
        "5. RAD ALT  SET DH",
        "-------------------",
        "SNOW LANDING:",
        "  APP 60 KT / 200 FT",
        "  HOLD REF / NO DRIFT",
        "  CLIMB VERT OUT",
        "-------------------",
        "AUTOROTATION:",
        "  65 KT MIN SINK",
        "  110 KT MAX GLIDE",
        "  FLARE 80 FT / CUSH",
    ]
    for i, ln in enumerate(lines):
        cd.text((kx0 + 18, ky0 + 62 + i * 28), ln, font=_font(15), fill=(34, 38, 42, 208))

    # 8. Folded Alaska Sectional Map (1792..2048, 512..1024)
    mx0, my0, mw, mh = MAP_UV
    cd.rectangle((mx0, my0, mx0 + mw, my0 + mh), fill=(208, 204, 188, 208))
    # Cook Inlet / Turnagain Arm blue shape + contour lines + magenta route
    cd.polygon([(mx0, my0 + 260), (mx0 + 90, my0 + 220), (mx0 + 170, my0 + 290),
                (mx0 + 256, my0 + 340), (mx0 + 256, my0 + 512), (mx0, my0 + 512)], fill=(122, 166, 196, 206))
    for k in range(5):
        cd.arc((mx0 + 20 + k * 14, my0 + 40 + k * 12, mx0 + 220 - k * 8, my0 + 220 - k * 10),
               180, 355, fill=(142, 118, 88, 200), width=2)
    cd.line((mx0 + 30, my0 + 180, mx0 + 140, my0 + 140, mx0 + 220, my0 + 260), fill=(176, 48, 128, 204), width=4)
    cd.text((mx0 + 24, my0 + 24), "ANCHORAGE SEC", font=_font(16), fill=(40, 48, 62, 204))
    cd.text((mx0 + 24, my0 + 380), "TURNAGAIN ARM", font=_font(15), fill=(38, 68, 96, 204))

    # Convert PIL canvas to numpy so we can synthesize procedural normal/roughness/AO textures!
    arr = np.array(color, dtype=np.uint8)

    def add_micro_region(reg, base_rgb, rough_val, metal_val, bump_scale, pattern="noise"):
        x0, y0, w, h = reg
        yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
        # Low-frequency smooth noise (64x64 upsampled) keeps color organic and lossless normal map compact!
        coarse = rng.normal(0.0, 1.0, (h // 8, w // 8)).astype(np.float32)
        hfield = np.asarray(Image.fromarray(coarse).resize((w, h), Image.Resampling.BICUBIC), dtype=np.float32)
        ao = np.full((h, w), 240.0, dtype=np.float32)
        r_map = np.full((h, w), rough_val * 255.0, dtype=np.float32)
        m_map = np.full((h, w), metal_val * 255.0, dtype=np.float32)
        col = np.zeros((h, w, 3), dtype=np.float32)
        col[:, :, 0], col[:, :, 1], col[:, :, 2] = base_rgb

        if pattern == "glare":
            pebble = np.sin(xx * 0.65) * np.sin(yy * 0.65) * 0.55 + hfield * 0.6
            hfield = pebble
            col += pebble[:, :, None] * 4.0
            r_map += pebble * 6.0
            stitch = (np.abs(yy - 42.0) < 2.2) & ((xx % 18.0) < 10.0)
            col[stitch] = np.array([76, 78, 80], dtype=np.float32)
            hfield[stitch] += 1.4
        elif pattern == "metal":
            hfield = np.sin(yy * 0.35) * 0.25 + hfield * 0.45
            col += hfield[:, :, None] * 4.5
            seam = (np.abs(xx - 256.0) < 2.0) | (np.abs(yy - 256.0) < 2.0)
            hfield[seam] -= 2.2
            ao[seam] -= 65.0
            col[seam] -= 10.0
            for rv in range(24, w, 32):
                d1 = np.hypot(xx - rv, yy - 242.0)
                d2 = np.hypot(xx - rv, yy - 270.0)
                riv = np.minimum(d1, d2) < 4.5
                hfield[riv] += 1.8
                m_map[riv] = 205.0
                r_map[riv] = 82.0
                col[riv] = np.array([128, 132, 136], dtype=np.float32)
        elif pattern == "floor":
            u = (xx % 32.0) - 16.0
            v = (yy % 32.0) - 16.0
            alt = (((xx // 32.0) + (yy // 32.0)) % 2.0) > 0.5
            lu = np.where(alt, (u + v) * 0.707, (u - v) * 0.707)
            lv = np.where(alt, (u - v) * 0.707, (u + v) * 0.707)
            tread = np.clip(1.0 - np.maximum(np.abs(lu) / 8.5, np.abs(lv) / 2.6), 0.0, 1.0)
            hfield = tread * 2.5 + hfield * 0.25
            col += tread[:, :, None] * 14.0
            m_map += tread * 85.0
            r_map -= tread * 38.0
            ao -= (1.0 - tread) * 24.0
        elif pattern == "quilt":
            d1 = np.abs(((xx + yy) % 64.0) - 32.0)
            d2 = np.abs(((xx - yy) % 64.0) - 32.0)
            stitch = np.minimum(d1, d2)
            puff = np.clip(stitch / 14.0, 0.0, 1.0)
            hfield = np.sqrt(puff) * 2.4 + hfield * 0.2
            seam = stitch < 2.2
            ao = 165.0 + 78.0 * puff
            col = col * (0.82 + 0.22 * puff[:, :, None])
            col[seam] *= 0.72
        elif pattern == "suit":
            weave = (np.sin(xx * 0.9) + np.sin(yy * 0.9)) * 0.30
            fold = np.sin(xx * 0.045 + yy * 0.025) * 1.2
            hfield = weave + fold + hfield * 0.3
            col += (fold * 4.5 + weave * 2.0)[:, :, None]
        elif pattern == "seat":
            rib = np.sin(yy * 0.16) * 1.5
            weave = np.sin(xx * 1.0) * np.sin(yy * 1.0) * 0.3
            hfield = rib + weave + hfield * 0.25
            col += rib[:, :, None] * 3.5
            ao -= np.clip(-rib, 0.0, 1.5) * 28.0
        elif pattern == "nose":
            hfield = hfield * 0.35
            col += hfield[:, :, None] * 3.5
            seam = (np.abs(xx - 128.0) < 2.0) | (np.abs(xx - 384.0) < 2.0)
            hfield[seam] -= 1.8
            ao[seam] -= 48.0

        gx = np.gradient(hfield, axis=1) * bump_scale
        gy = np.gradient(hfield, axis=0) * bump_scale
        arr[y0:y0 + h, x0:x0 + w, :3] = np.clip(col, 0, 255).astype(np.uint8)
        arr[y0:y0 + h, x0:x0 + w, 3] = np.clip(r_map, 16, 248).astype(np.uint8)
        # Quantize normal slopes to step 8 for ultra-compact lossless WebP without visible banding
        nx_q = np.clip(np.round((128.0 - gx * 24.0) / 8.0) * 8.0, 16, 240)
        ny_q = np.clip(np.round((128.0 - gy * 24.0) / 8.0) * 8.0, 16, 240)
        detail_arr[y0:y0 + h, x0:x0 + w, 0] = nx_q.astype(np.uint8)
        detail_arr[y0:y0 + h, x0:x0 + w, 1] = ny_q.astype(np.uint8)
        detail_arr[y0:y0 + h, x0:x0 + w, 2] = np.clip(ao, 40, 255).astype(np.uint8)
        detail_arr[y0:y0 + h, x0:x0 + w, 3] = np.clip(m_map, 0, 255).astype(np.uint8)

    add_micro_region(GLARE_UV, (28, 30, 32), 0.80, 0.02, 1.8, "glare")
    add_micro_region(METAL_UV, (52, 56, 60), 0.46, 0.34, 1.5, "metal")
    add_micro_region(FLOOR_UV, (46, 49, 52), 0.56, 0.42, 2.2, "floor")
    add_micro_region(QUILT_UV, (58, 63, 56), 0.90, 0.00, 2.4, "quilt")
    add_micro_region(SUIT_UV,  (72, 82, 64), 0.88, 0.00, 1.4, "suit")
    add_micro_region(SEAT_UV,  (42, 44, 46), 0.90, 0.00, 1.8, "seat")
    add_micro_region(NOSE_UV,  (30, 33, 34), 0.78, 0.06, 1.2, "nose")

    # 9. Material swatches (bottom-right 512x512)
    for i, name in enumerate(SWATCH_NAMES):
        r, g, b, rough, metal, ao = SWATCHES[name]
        sx = 1536 + (i % 16) * 32
        sy = 1536 + (i // 16) * 32
        arr[sy:sy + 32, sx:sx + 32, 0] = r
        arr[sy:sy + 32, sx:sx + 32, 1] = g
        arr[sy:sy + 32, sx:sx + 32, 2] = b
        arr[sy:sy + 32, sx:sx + 32, 3] = int(round(rough * 255))
        detail_arr[sy:sy + 32, sx:sx + 32, 0] = 128
        detail_arr[sy:sy + 32, sx:sx + 32, 1] = 128
        detail_arr[sy:sy + 32, sx:sx + 32, 2] = int(round(ao * 255))
        detail_arr[sy:sy + 32, sx:sx + 32, 3] = int(round(metal * 255))

    # Quantize roughness alpha to step 8 (matches pack.py, dramatically improves WebP size)
    arr[:, :, 3] = np.clip((arr[:, :, 3].astype(int) + 4) // 8 * 8, 8, 248).astype(np.uint8)
    # Quantize detail AO/metal cleanly while keeping normals lossless
    detail_arr[:, :, 2] = np.clip((detail_arr[:, :, 2].astype(int) + 2) // 4 * 4, 0, 255).astype(np.uint8)
    detail_arr[:, :, 3] = np.clip((detail_arr[:, :, 3].astype(int) + 4) // 8 * 8, 0, 255).astype(np.uint8)

    color_path = OUT / "heron_cockpit_color.webp"
    detail_path = OUT / "heron_cockpit_detail.webp"
    Image.fromarray(arr, "RGBA").save(color_path, "WEBP", quality=92, method=6, alpha_quality=100, exact=True)
    Image.fromarray(detail_arr, "RGBA").save(detail_path, "WEBP", lossless=True, exact=True, method=6)
    print(f"wrote {color_path.name}: {color_path.stat().st_size:,} bytes")
    print(f"wrote {detail_path.name}: {detail_path.stat().st_size:,} bytes")


# ==============================================================================
# 2. CLOSED SHELL, FRAMING, DOORS, GLAZING, OVERHEAD, WIPERS, SUN VISORS
# ==============================================================================

def add_pillar_beam(part, a, b, inward, width=0.056, depth=0.046, screws=7):
    """Multi-step aerospace structural pillar with rubber gasket, gunmetal frame, worn inner chamfer, and screw row."""
    axis = v_unit(v_sub(b, a))
    inw = v_unit(v_sub(inward, v_scale(axis, v_dot(inward, axis))))
    side = v_unit(v_cross(axis, inw))
    # Cross-section profile (side_off, inw_off, swatch)
    hw = width * 0.5
    hd = depth * 0.5
    prof = [
        (-hw - 0.010, -hd * 0.6, "rubber"),
        (-hw,          0.0,      "frame_dark"),
        (-hw * 0.78,   hd * 0.85,"worn_edge"),
        (-hw * 0.62,   hd,       "gunmetal"),
        ( hw * 0.62,   hd,       "gunmetal"),
        ( hw * 0.78,   hd * 0.85,"worn_edge"),
        ( hw,          0.0,      "frame_dark"),
        ( hw + 0.010, -hd * 0.6, "rubber"),
        ( hw,         -hd,       "black_matte"),
        (-hw,         -hd,       "black_matte"),
    ]
    def ring_at(p):
        return [v_add(p, v_add(v_scale(side, so), v_scale(inw, io))) for so, io, _ in prof]

    ra, rb = ring_at(a), ring_at(b)
    n = len(prof)
    for k in range(n):
        m = (k + 1) % n
        mid_off = (prof[k][0] + prof[m][0]) * 0.5, (prof[k][1] + prof[m][1]) * 0.5
        out_dir = v_add(v_scale(side, mid_off[0]), v_scale(inw, mid_off[1]))
        part.quad([ra[k], ra[m], rb[m], rb[k]], prof[k][2], out_dir)
    # Cap both ends so no hollow tubes exist
    part.quad(ra, "frame_dark", v_scale(axis, -1.0))
    part.quad(rb, "frame_dark", axis)
    # Row of screws along the inner face
    for i in range(1, screws + 1):
        f = i / (screws + 1)
        sp = v_add(v_lerp(a, b, f), v_scale(inw, hd + 0.0005))
        part.screw(sp, inw, r=0.0040)


def build_shell():
    """Watertight 360-degree cabin enclosure + glazing + trimmed doors + pillars + wipers + sun visors."""
    s = Part("shell")

    # Key structural corners (mirrored symmetrically about CX = -0.61):
    # Right side (+1), Left side (-1)
    # Lower windscreen sill: z = 0.86, y = -0.34, x = CX +/- 0.94 (tapers inward at nose)
    # Upper windscreen header: z = 0.28, y = +0.165, x = CX +/- 0.94
    # Door front post (A-pillar aft edge): z = 0.44 at sill (y=-0.56), z = 0.28 at roof (y=+0.19), x = CX +/- 1.09
    # Door rear post (B-pillar): z = -0.78, x = CX +/- 1.09, y = FLOOR_Y .. +0.21
    # Rear cabin bulkhead: z = -3.40, x = CX +/- 1.09, y = FLOOR_Y .. +0.21 (crown +0.34)
    Z_WS_BOT = 0.86
    Y_WS_BOT = -0.34
    Z_WS_TOP = 0.40
    Y_WS_TOP = 0.265
    Z_AFT_DOOR = -0.78
    Z_REAR = -3.40
    ROOF_C = 0.375
    ROOF_S = 0.275
    W_WS = 0.94  # half width of front windscreen at pillars

    # --- A. FLOOR & LOWER NOSE CHIN WELLS ---
    # Main cockpit + rear cabin floorboard
    s.quad_region([(XL, FLOOR_Y, Z_WS_BOT), (XR, FLOOR_Y, Z_WS_BOT),
                   (XR, FLOOR_Y, Z_REAR), (XL, FLOOR_Y, Z_REAR)],
                  FLOOR_UV, (0, 1, 0), uv_box=(0, 0, 1, 1))
    # Forward chin extension: steep dark anti-glare nose dropping steeper (-45 deg) than the leaning
    # sightline (-37.7 deg) so no nose plate ever peeks above the glareshield in snow or dusk lean views.
    Z_NOSE_TIP = 1.32
    Y_NOSE_MID = -0.82
    # Central chin spine (solid between left/right chin windows)
    s.quad_region([(CX - 0.16, Y_WS_BOT - 0.015, Z_WS_BOT), (CX + 0.16, Y_WS_BOT - 0.015, Z_WS_BOT),
                   (CX + 0.14, Y_NOSE_MID, Z_NOSE_TIP), (CX - 0.14, Y_NOSE_MID, Z_NOSE_TIP)],
                  NOSE_UV, (0, 1, 0))
    # Lower solid belly pan under the chin windows so downward rays hit glass or solid, never empty air
    s.quad([(XL, FLOOR_Y, Z_WS_BOT), (XR, FLOOR_Y, Z_WS_BOT),
            (CX + 0.72, FLOOR_Y + 0.04, Z_NOSE_TIP), (CX - 0.72, FLOOR_Y + 0.04, Z_NOSE_TIP)],
           "black_matte", (0, 1, 0))
    # Front nose bulkhead closing the very tip at z = Z_NOSE_TIP
    s.quad([(CX - 0.72, FLOOR_Y + 0.04, Z_NOSE_TIP), (CX + 0.72, FLOOR_Y + 0.04, Z_NOSE_TIP),
            (CX + 0.72, Y_NOSE_MID, Z_NOSE_TIP), (CX - 0.72, Y_NOSE_MID, Z_NOSE_TIP)],
           "black_matte", (0, 0, -1))

    for side in (-1, 1):
        xs_in = CX + side * 0.16
        xs_out = CX + side * W_WS
        x_wall = CX + side * HALF_W
        # Sloping exterior nose cowling ahead of the windscreen (MATTE CHARCOAL ANTI-GLARE, below sightline!)
        # Slopes cleanly DOWN from Y_WS_BOT - 0.015 (-0.355) at z=0.86 to Y_NOSE_MID (-0.82) at z=1.32 (-45 deg)!
        p_n0 = (xs_in, Y_WS_BOT - 0.015, Z_WS_BOT)
        p_n1 = (xs_out, Y_WS_BOT - 0.030, Z_WS_BOT)
        p_n2 = (CX + side * 0.72, Y_NOSE_MID, Z_NOSE_TIP)
        p_n3 = (CX + side * 0.14, Y_NOSE_MID, Z_NOSE_TIP)
        s.quad_region([p_n0, p_n1, p_n2, p_n3], NOSE_UV, (0, 1, 0))
        # Outer nose cheek panel closing side between nose top and chin window
        s.quad([p_n1, (x_wall, SILL_Y, 0.44), (x_wall, FLOOR_Y, 0.44), (CX + side * 0.72, FLOOR_Y + 0.04, Z_NOSE_TIP), p_n2],
               "frame_dark", (-side, 0, -0.3))
        # Lower chin glass window below the instrument panel (for vertical hover reference!)
        cw_in_bot = (CX + side * 0.16, FLOOR_Y, Z_WS_BOT)
        cw_out_bot = (CX + side * 0.86, FLOOR_Y, Z_WS_BOT)
        cw_out_top = (CX + side * 0.86, -0.68, Z_WS_BOT + 0.28)
        cw_in_top = (CX + side * 0.16, -0.68, Z_WS_BOT + 0.28)
        s.quad([cw_in_bot, cw_out_bot, cw_out_top, cw_in_top], None, (0, 0.5, -0.85), mat="canopy_glass")
        # Solid wall above chin window up to windscreen sill
        s.quad([cw_in_top, cw_out_top, (xs_out, Y_WS_BOT, Z_WS_BOT), (xs_in, Y_WS_BOT, Z_WS_BOT)],
               "charcoal", (0, 0, -1))
        # Solid side filler beside chin window
        s.quad([cw_out_bot, (x_wall, FLOOR_Y, 0.44), (x_wall, SILL_Y, 0.44), (xs_out, Y_WS_BOT, Z_WS_BOT), cw_out_top],
               "frame_dark", (-side, 0, -0.2))
        # Chin window rubber frame
        for a, b in ((cw_in_bot, cw_out_bot), (cw_out_bot, cw_out_top), (cw_out_top, cw_in_top), (cw_in_top, cw_in_bot)):
            s.tube(a, b, 0.014, "rubber", sides=6)

    # --- B. FRONT WINDSCREENS, QUARTER WINDOWS & OVERHEAD GREENHOUSE GLAZING ---
    for side in (-1, 1):
        # Main front windscreen pane (flat aerospace laminated glass)
        ws_in_b = (CX + side * 0.035, Y_WS_BOT, Z_WS_BOT)
        ws_out_b = (CX + side * W_WS, Y_WS_BOT, Z_WS_BOT)
        ws_out_t = (CX + side * W_WS, Y_WS_TOP, Z_WS_TOP)
        ws_in_t = (CX + side * 0.035, Y_WS_TOP, Z_WS_TOP)
        s.quad([ws_in_b, ws_out_b, ws_out_t, ws_in_t], None, (0, 0.55, -0.83), mat="canopy_glass")

        # Forward side quarter window (between A-pillar and door front post!)
        x_w = CX + side * HALF_W
        qw0 = ws_out_b
        qw1 = (x_w, SILL_Y, 0.44)
        qw2 = (x_w, ROOF_S, Z_WS_TOP)
        qw3 = ws_out_t
        s.quad([qw0, qw1, qw2, qw3], None, (-side, 0.15, -0.45), mat="canopy_glass")
        # Solid lower corner wedge below quarter window (NO SKY GAP AT GLARE SHIELD CORNER!)
        s.quad([ws_out_b, (x_w, Y_WS_BOT - 0.18, 0.52), (x_w, SILL_Y, 0.44)], "frame_dark", (-side, 0.2, -0.5))

        # Sloped front roof brow closing the step between windscreen header (Y_WS_TOP) and overhead roof (ROOF_C/ROOF_S)
        s.quad([
            (CX + side * 0.0, Y_WS_TOP, Z_WS_TOP),
            (CX + side * W_WS, Y_WS_TOP, Z_WS_TOP),
            (CX + side * 0.34, ROOF_C, Z_WS_TOP),
            (CX + side * 0.0, ROOF_C, Z_WS_TOP),
        ], "frame_dark", (0, -0.35, -0.94))
        s.quad([
            (CX + side * W_WS, Y_WS_TOP, Z_WS_TOP),
            (x_w, ROOF_S, Z_WS_TOP),
            (CX + side * 0.34, ROOF_C, Z_WS_TOP),
        ], "frame_dark", (-side * 0.3, -0.35, -0.88))

        # Overhead greenhouse skylight window (flanking overhead console)
        oh0 = (CX + side * 0.34, ROOF_C, Z_WS_TOP)
        oh1 = (CX + side * W_WS, Y_WS_TOP, Z_WS_TOP)
        oh2 = (x_w, ROOF_S, Z_AFT_DOOR)
        oh3 = (CX + side * 0.34, ROOF_C, Z_AFT_DOOR)
        # Also close the tiny triangle between (W_WS, Y_WS_TOP, Z_WS_TOP), (x_w, ROOF_S, Z_WS_TOP), and oh2
        s.quad([oh1, (x_w, ROOF_S, Z_WS_TOP), oh2], None, (-side * 0.25, -0.96, 0.0), mat="canopy_glass")
        # Split into glass forward half + solid quilted roof aft of z = -0.36
        z_mid_oh = -0.36
        f_oh = (z_mid_oh - Z_WS_TOP) / (Z_AFT_DOOR - Z_WS_TOP)
        ohm_in = v_lerp(oh0, oh3, f_oh)
        ohm_out = v_lerp(oh1, oh2, f_oh)
        s.quad([oh0, oh1, ohm_out, ohm_in], None, (-side * 0.25, -0.96, 0.0), mat="canopy_glass")
        s.quad_region([ohm_in, ohm_out, oh2, oh3], QUILT_UV, (-side * 0.25, -0.96, 0.0))

        # Side cockpit door window (between z = 0.44 and z = Z_AFT_DOOR = -0.78)
        dw0 = (x_w, SILL_Y, 0.44)
        dw1 = (x_w, SILL_Y, Z_AFT_DOOR)
        dw2 = (x_w, ROOF_S, Z_AFT_DOOR)
        dw3 = (x_w, ROOF_S, Z_WS_TOP)
        s.quad([dw0, dw1, dw2, dw3], None, (-side, 0, 0), mat="canopy_glass")

        # Lower cockpit door interior (solid, quilted + ribbed trim + map case + cables + latch!)
        s.quad_region([(x_w, SILL_Y, 0.44), (x_w, SILL_Y, Z_AFT_DOOR),
                       (x_w, FLOOR_Y, Z_AFT_DOOR), (x_w, FLOOR_Y, 0.44)],
                      QUILT_UV, (-side, 0, 0))
        # Rounded padded armrest sill along door
        s.tube((x_w - side * 0.025, SILL_Y, 0.44), (x_w - side * 0.025, SILL_Y, Z_AFT_DOOR), 0.032, "rubber", sides=10)
        s.tube((x_w - side * 0.015, SILL_Y + 0.020, 0.44), (x_w - side * 0.015, SILL_Y + 0.020, Z_AFT_DOOR), 0.014, "worn_edge", sides=6)
        # Structural vertical ribs on inner door
        for rz in (-0.62, -0.25, 0.14):
            s.box((x_w - side * 0.016, (FLOOR_Y + SILL_Y) * 0.5, rz), (0.016, (SILL_Y - FLOOR_Y) * 0.47, 0.022), "gunmetal")
            for sy in (-0.98, -0.82, -0.66):
                s.screw((x_w - side * 0.033, sy, rz), (-side, 0, 0), r=0.0038)
        # Bundled cockpit cable looms running along lower door sill
        for ky, kr, kp in ((SILL_Y - 0.048, 0.009, "rubber"), (SILL_Y - 0.068, 0.007, "cable_grey")):
            s.tube((x_w - side * 0.030, ky, 0.42), (x_w - side * 0.030, ky, Z_AFT_DOOR + 0.04), kr, kp, sides=6)
        # Cable P-clamps
        for cz in (-0.50, -0.15, 0.20):
            s.box((x_w - side * 0.028, SILL_Y - 0.058, cz), (0.012, 0.026, 0.008), "steel")
        # Map case / chart pocket on lower door with folded Alaska sectional chart peeking out!
        mp_x = x_w - side * 0.032
        s.box((mp_x, -0.84, 0.02), (0.018, 0.11, 0.14), "frame_dark")
        s.box((mp_x - side * 0.012, -0.73, 0.02), (0.008, 0.012, 0.142), "worn_edge")
        # Folded chart protruding from map case
        ch_x = mp_x - side * 0.006
        s.quad_region([(ch_x, -0.66, -0.09), (ch_x, -0.66, 0.12),
                       (ch_x, -0.76, 0.12), (ch_x, -0.76, -0.09)],
                      MAP_UV, (-side, 0, 0))
        # Door latch handle (brushed steel) + red emergency door-jettison handle!
        s.box((x_w - side * 0.035, SILL_Y - 0.09, -0.38), (0.020, 0.028, 0.075), "gunmetal")
        s.tube((x_w - side * 0.052, SILL_Y - 0.09, -0.41), (x_w - side * 0.052, SILL_Y - 0.09, -0.30), 0.010, "steel", sides=8)
        # Emergency jettison red/yellow handle near door front lower post
        s.box((x_w - side * 0.034, SILL_Y - 0.11, 0.24), (0.020, 0.045, 0.042), "hazard_yel")
        s.tube((x_w - side * 0.055, SILL_Y - 0.14, 0.24), (x_w - side * 0.055, SILL_Y - 0.07, 0.24), 0.011, "red_guard", sides=8)

    # --- C. STRUCTURAL PILLARS, WINDOW FRAMES, RUBBER SEALS, SCREWS & GRAB HANDLES ---
    # 1. Centre windscreen post (from glare shield base up to overhead header!)
    add_pillar_beam(s, (CX, Y_WS_BOT - 0.02, Z_WS_BOT), (CX, Y_WS_TOP + 0.02, Z_WS_TOP),
                    inward=(0, -0.5, -0.86), width=0.064, depth=0.052, screws=7)
    # 2. Upper windscreen header bow (running across top of both windscreens!)
    for side in (-1, 1):
        add_pillar_beam(s, (CX, Y_WS_TOP + 0.015, Z_WS_TOP), (CX + side * W_WS, Y_WS_TOP + 0.01, Z_WS_TOP),
                        inward=(0, -0.45, -0.89), width=0.062, depth=0.050, screws=8)
        # Right & Left main A-pillars (windscreen outer posts!)
        add_pillar_beam(s, (CX + side * W_WS, Y_WS_BOT - 0.03, Z_WS_BOT),
                        (CX + side * W_WS, Y_WS_TOP + 0.01, Z_WS_TOP),
                        inward=(-side * 0.65, -0.25, -0.72), width=0.060, depth=0.054, screws=7)
        # Quarter-window aft / door front post
        x_w = CX + side * HALF_W
        add_pillar_beam(s, (x_w, SILL_Y - 0.02, 0.44), (x_w, ROOF_S + 0.01, Z_WS_TOP),
                        inward=(-side * 0.85, 0.0, -0.52), width=0.054, depth=0.044, screws=6)
        # Quarter-window upper & lower trim bars
        add_pillar_beam(s, (CX + side * W_WS, Y_WS_TOP + 0.01, Z_WS_TOP), (x_w, ROOF_S + 0.01, Z_WS_TOP),
                        inward=(-side * 0.4, -0.8, -0.4), width=0.044, depth=0.038, screws=3)
        add_pillar_beam(s, (CX + side * W_WS, Y_WS_BOT - 0.01, Z_WS_BOT), (x_w, SILL_Y, 0.44),
                        inward=(-side * 0.5, 0.7, -0.5), width=0.048, depth=0.040, screws=4)
        # Door upper roof rail (extended +/-2 cm so B-pillar and A-pillar joints are 100% light-tight!)
        add_pillar_beam(s, (x_w, ROOF_S + 0.01, Z_WS_TOP + 0.02), (x_w, ROOF_S + 0.01, Z_AFT_DOOR - 0.03),
                        inward=(-side * 0.7, -0.7, 0.0), width=0.062, depth=0.050, screws=7)
        # B-pillar (heavy structural column behind cockpit doors)
        add_pillar_beam(s, (x_w, FLOOR_Y, Z_AFT_DOOR), (x_w, ROOF_S + 0.04, Z_AFT_DOOR),
                        inward=(-side * 0.85, 0.0, 0.52), width=0.105, depth=0.080, screws=8)
        # Overhead skylight transverse frame bar
        add_pillar_beam(s, (CX + side * 0.33, ROOF_C - 0.02, -0.36), (x_w, ROOF_S + 0.01, -0.36),
                        inward=(0, -1, 0), width=0.046, depth=0.038, screws=4)
        # A-pillar cockpit grab handle (matte black knurled bar on metallic standoffs)
        gh_b = (CX + side * (W_WS - 0.03), -0.16, 0.72)
        gh_t = (CX + side * (W_WS - 0.03), 0.08, 0.53)
        gh_off = (-side * 0.042, 0.0, -0.036)
        s.tube(gh_b, v_add(gh_b, gh_off), 0.009, "gunmetal", sides=6)
        s.tube(gh_t, v_add(gh_t, gh_off), 0.009, "gunmetal", sides=6)
        s.tube(v_add(gh_b, gh_off), v_add(gh_t, gh_off), 0.013, "rubber", sides=8)

    # --- D. REAR CABIN ENCLOSURE (100% CLOSED BEHIND THE SEATS, z = -0.78 .. -3.40) ---
    # Overhead structural arch at B-pillar (z = Z_AFT_DOOR)
    s.quad_region([(XL, ROOF_S, Z_AFT_DOOR), (CX - 0.34, ROOF_C, Z_AFT_DOOR),
                   (CX - 0.34, ROOF_C, Z_REAR), (XL, ROOF_S, Z_REAR)], QUILT_UV, (0.2, -0.98, 0))
    s.quad_region([(CX + 0.34, ROOF_C, Z_AFT_DOOR), (XR, ROOF_S, Z_AFT_DOOR),
                   (XR, ROOF_S, Z_REAR), (CX + 0.34, ROOF_C, Z_REAR)], QUILT_UV, (-0.2, -0.98, 0))
    s.quad_region([(CX - 0.34, ROOF_C, Z_WS_TOP), (CX + 0.34, ROOF_C, Z_WS_TOP),
                   (CX + 0.34, ROOF_C, Z_REAR), (CX - 0.34, ROOF_C, Z_REAR)], QUILT_UV, (0, -1, 0))
    # Rear closed bulkhead at z = Z_REAR (two quads: main wall + arched crown)
    s.quad_region([(XL, ROOF_S, Z_REAR), (XR, ROOF_S, Z_REAR),
                   (XR, FLOOR_Y, Z_REAR), (XL, FLOOR_Y, Z_REAR)], QUILT_UV, (0, 0, 1))
    s.quad_region([(XL, ROOF_S, Z_REAR), (CX - 0.34, ROOF_C, Z_REAR),
                   (CX + 0.34, ROOF_C, Z_REAR), (XR, ROOF_S, Z_REAR)], QUILT_UV, (0, 0, 1))
    # Rear cabin side walls with framed cabin windows!
    for side in (-1, 1):
        x_w = CX + side * HALF_W
        # Lower wall below cabin window
        s.quad_region([(x_w, -0.46, Z_AFT_DOOR), (x_w, -0.46, Z_REAR),
                       (x_w, FLOOR_Y, Z_REAR), (x_w, FLOOR_Y, Z_AFT_DOOR)], QUILT_UV, (-side, 0, 0))
        # Upper header above cabin window
        s.quad_region([(x_w, ROOF_S, Z_AFT_DOOR), (x_w, ROOF_S, Z_REAR),
                       (x_w, 0.08, Z_REAR), (x_w, 0.08, Z_AFT_DOOR)], QUILT_UV, (-side, 0, 0))
        # Forward & aft pillars flanking cabin window
        s.quad_region([(x_w, 0.08, Z_AFT_DOOR), (x_w, 0.08, -1.12),
                       (x_w, -0.46, -1.12), (x_w, -0.46, Z_AFT_DOOR)], QUILT_UV, (-side, 0, 0))
        s.quad_region([(x_w, 0.08, -2.55), (x_w, 0.08, Z_REAR),
                       (x_w, -0.46, Z_REAR), (x_w, -0.46, -2.55)], QUILT_UV, (-side, 0, 0))
        # Cabin window glass
        s.quad([(x_w, -0.46, -1.12), (x_w, -0.46, -2.55), (x_w, 0.08, -2.55), (x_w, 0.08, -1.12)],
               None, (-side, 0, 0), mat="canopy_glass")
        # Cabin window rubber surround
        for a, b in (((x_w, -0.46, -1.12), (x_w, -0.46, -2.55)), ((x_w, 0.08, -1.12), (x_w, 0.08, -2.55)),
                     ((x_w, -0.46, -1.12), (x_w, 0.08, -1.12)), ((x_w, -0.46, -2.55), (x_w, 0.08, -2.55))):
            s.tube(a, b, 0.018, "rubber", sides=6)
        # Overhead cabin ceiling structural ribs
        for rz in (-1.35, -2.05, -2.75):
            s.tube((x_w, ROOF_S - 0.01, rz), (CX + side * 0.34, ROOF_C - 0.02, rz), 0.018, "frame_dark", sides=6)
    # Rear cabin folded troop seats & hoist equipment rack (visual depth when looking back!)
    s.box((CX, -0.68, -3.15), (0.86, 0.04, 0.20), "seat_cloth")
    s.box((CX, -0.36, -3.33), (0.86, 0.28, 0.04), "seat_cloth")
    for sx in (-1.35, -0.85, -0.35, 0.15):
        s.tube((sx, FLOOR_Y, -3.02), (sx, -0.68, -3.02), 0.014, "gunmetal", sides=6)
    # Overhead cabin dome lamp
    s.box((CX, ROOF_C - 0.02, -1.75), (0.09, 0.018, 0.14), "gunmetal")
    s.box((CX, ROOF_C - 0.036, -1.75), (0.06, 0.005, 0.10), "white_ink", mat="light_white")

    # --- E. LOW-PROFILE ARTICULATED WINDSCREEN WIPERS WITH MOTORS ---
    # Parked neatly low along the bottom windscreen sill (shallow 19 deg angle) hugging the glass cleanly!
    ws_up = v_unit((0.0, Y_WS_TOP - Y_WS_BOT, Z_WS_TOP - Z_WS_BOT))
    ws_out = v_unit((0.0, -(Z_WS_TOP - Z_WS_BOT), Y_WS_TOP - Y_WS_BOT))  # outward normal of windscreen
    for side in (-1, 1):
        # Compact wiper electric motor & gearbox housing bolted to lower windscreen cowl
        mx = CX + side * 0.13
        m_pos = (mx, Y_WS_BOT - 0.018, Z_WS_BOT + 0.030)
        s.tube(v_add(m_pos, (-side * 0.042, 0, 0)), v_add(m_pos, (side * 0.042, 0, 0)), 0.022, "black_matte", sides=10)
        s.box(v_add(m_pos, (0, 0.016, -0.010)), (0.020, 0.018, 0.020), "gunmetal")
        # Splined pivot shaft & stainless cap nut coming through cowl
        piv = (mx, Y_WS_BOT + 0.008, Z_WS_BOT + 0.004)
        piv_out = v_add(piv, v_scale(ws_out, 0.020))
        s.tube(piv, piv_out, 0.009, "steel", sides=8)
        s.tube(piv_out, v_add(piv_out, v_scale(ws_out, 0.008)), 0.012, "black_matte", sides=6)
        # Sleek flat matte-black wiper arm parked LOW along bottom of windscreen (~19 deg above horizontal)
        arm_dir = v_unit(v_add(v_scale((side, 0.0, 0.0), 0.94), v_scale(ws_up, 0.34)))
        arm_side = v_unit(v_cross(ws_out, arm_dir))
        p_elbow = v_add(piv_out, v_scale(arm_dir, 0.22))
        p_tip = v_add(piv_out, v_scale(arm_dir, 0.42))
        # Main tapered flat arm + slim secondary pantograph link close together (7 mm apart, NOT a ladder!)
        s.tube(piv_out, p_elbow, 0.0055, "black_matte", sides=6, r2=0.0042)
        s.tube(v_add(piv_out, v_scale(arm_side, 0.008)), v_add(p_elbow, v_scale(arm_side, 0.006)), 0.0030, "gunmetal", sides=5)
        # Articulated rocker bridge & slim contoured rubber wiper blade sitting flush on the glass
        b_mid = v_lerp(p_elbow, p_tip, 0.42)
        b_lo = v_add(b_mid, v_scale(arm_dir, -0.14))
        b_hi = v_add(b_mid, v_scale(arm_dir, +0.16))
        bridge_out = v_scale(ws_out, 0.006)
        glass_touch = v_scale(ws_out, -0.012)
        s.tube(p_elbow, v_add(b_mid, bridge_out), 0.0042, "gunmetal", sides=6)
        s.tube(v_add(b_lo, bridge_out), v_add(b_hi, bridge_out), 0.0038, "black_matte", sides=6)
        for f in (0.10, 0.38, 0.65, 0.90):
            cp = v_lerp(b_lo, b_hi, f)
            s.tube(v_add(cp, bridge_out), v_add(cp, glass_touch), 0.0022, "steel", sides=4)
        s.tube(v_add(b_lo, glass_touch), v_add(b_hi, glass_touch), 0.0035, "rubber", sides=5)

    # --- F. TWIN STOWED SUN VISORS + STANDBY MAGNETIC COMPASS ---
    for side in (-1, 1):
        # Stainless slide rail bolted neatly under the raised upper windscreen header
        r0 = (CX + side * 0.14, Y_WS_TOP - 0.016, Z_WS_TOP - 0.018)
        r1 = (CX + side * 0.78, Y_WS_TOP - 0.016, Z_WS_TOP - 0.018)
        s.tube(r0, r1, 0.0065, "steel", sides=8)
        for rp in (r0, r1):
            s.box(v_add(rp, (0, 0.015, 0.008)), (0.013, 0.016, 0.015), "gunmetal")
            s.screw(v_add(rp, (0, 0.013, -0.009)), (0, 0, -1), r=0.0030)
        # Sleek smoked sun visor stowed neatly flush along the upper windscreen brow (zero obstruction in neutral OR leaning!)
        v_top_l = (CX + side * 0.24, Y_WS_TOP - 0.012, Z_WS_TOP - 0.008)
        v_top_r = (CX + side * 0.74, Y_WS_TOP - 0.012, Z_WS_TOP - 0.008)
        v_bot_r = (CX + side * 0.74, Y_WS_TOP - 0.026, Z_WS_TOP + 0.056)
        v_bot_l = (CX + side * 0.24, Y_WS_TOP - 0.026, Z_WS_TOP + 0.056)
        # Top clamping bar + pivot friction thumbscrew
        s.tube(v_top_l, v_top_r, 0.006, "gunmetal", sides=6)
        s.rotary_knob(v_add(v_top_l, (side * 0.018, 0, -0.008)), (0, 0, -1), r=0.0075, h=0.010, paint="rubber")
        # Tinted translucent visor plate (3 mm thick solid plate)
        v_mid = v_scale(v_add(v_add(v_top_l, v_top_r), v_add(v_bot_l, v_bot_r)), 0.25)
        v_ax_x = (1.0, 0.0, 0.0)
        v_ax_y = v_unit(v_sub(v_top_l, v_bot_l))
        v_ax_z = v_unit(v_cross(v_ax_x, v_ax_y))
        v_hw = abs(v_top_r[0] - v_top_l[0]) * 0.5
        v_hh = v_len(v_sub(v_top_l, v_bot_l)) * 0.5
        s.box(v_mid, (v_hw, v_hh, 0.0018), "sun_visor", mat="visor", axes=(v_ax_x, v_ax_y, v_ax_z))

    # Standby magnetic ("whiskey") compass bolted cleanly to upper centre windscreen post
    comp_p = (CX, 0.145, 0.455)
    s.box(v_add(comp_p, (0, 0.032, 0.020)), (0.014, 0.028, 0.016), "gunmetal")
    s.box(comp_p, (0.034, 0.028, 0.026), "black_matte")
    s.quad([(CX - 0.024, 0.160, 0.428), (CX + 0.024, 0.160, 0.428),
            (CX + 0.024, 0.130, 0.428), (CX - 0.024, 0.130, 0.428)], "white_ink", (0, 0, -1))
    s.quad([(CX - 0.0025, 0.160, 0.427), (CX + 0.0025, 0.160, 0.427),
            (CX + 0.0025, 0.130, 0.427), (CX - 0.0025, 0.130, 0.427)], "amber_led", (0, 0, -1))

    return s


# ==============================================================================
# 3. MAIN INSTRUMENT PANEL, GLARE SHIELD, 4 LIVE MFDs & STANDBY ROW
# ==============================================================================

def add_mfd_bezel(part, cx, cy, w=0.222, h=0.194):
    """3D bevelled MFD housing with 20 soft keys, corner dimmer knobs, and corner fasteners."""
    sw, sh = 0.168, 0.142  # active screen dimensions
    hw, hh = w * 0.5, h * 0.5
    hsw, hsh = sw * 0.5, sh * 0.5
    d_out = 0.018
    d_in = 0.005

    def frame_ring(rx, ry, off):
        return [
            panel_pt(cx - rx, cy + ry, off),
            panel_pt(cx + rx, cy + ry, off),
            panel_pt(cx + rx, cy - ry, off),
            panel_pt(cx - rx, cy - ry, off),
        ]

    outer_b = frame_ring(hw + 0.005, hh + 0.005, 0.001)
    outer_f = frame_ring(hw, hh, d_out)
    inner_f = frame_ring(hsw + 0.006, hsh + 0.006, d_out)
    inner_b = frame_ring(hsw, hsh, d_in)

    for k in range(4):
        m = (k + 1) % 4
        # Outer bevel skirt
        part.quad([outer_b[k], outer_b[m], outer_f[m], outer_f[k]], "worn_edge",
                  v_add(PANEL_NORM, ([-1, 0, 1, 0][k] * 0.6, [0, 1, 0, -1][k] * 0.6, 0)))
        # Flat bezel face
        part.quad([outer_f[k], outer_f[m], inner_f[m], inner_f[k]], "bezel", PANEL_NORM)
        # Recessed inner bevel around glass
        part.quad([inner_f[k], inner_f[m], inner_b[m], inner_b[k]], "black_matte", PANEL_NORM)

    # 20 tactile 3D soft keys (5 per side) with tiny white legend bars
    ax_x = (1.0, 0.0, 0.0)
    for idx in range(5):
        f = -0.68 + idx * 0.34
        # Left & right soft keys
        for sx in (-1, 1):
            kp = panel_pt(cx + sx * (hsw + 0.017), cy + f * hsh, d_out + 0.004)
            part.box(kp, (0.007, 0.006, 0.005), "key_cap", axes=(ax_x, PANEL_UP, PANEL_NORM))
            lp = panel_pt(cx + sx * (hsw + 0.017), cy + f * hsh, d_out + 0.0095)
            part.box(lp, (0.0035, 0.0012, 0.0008), "white_ink", axes=(ax_x, PANEL_UP, PANEL_NORM))
        # Top & bottom soft keys
        for sy in (-1, 1):
            kp = panel_pt(cx + f * hsw, cy + sy * (hsh + 0.016), d_out + 0.004)
            part.box(kp, (0.0065, 0.0055, 0.005), "key_cap", axes=(ax_x, PANEL_UP, PANEL_NORM))
            lp = panel_pt(cx + f * hsw, cy + sy * (hsh + 0.016), d_out + 0.0095)
            part.box(lp, (0.0035, 0.0012, 0.0008), "white_ink", axes=(ax_x, PANEL_UP, PANEL_NORM))

    # Corner brightness/gain knobs (bottom corners) & fasteners (top corners)
    for sx in (-1, 1):
        part.rotary_knob(panel_pt(cx + sx * (hw - 0.014), cy - (hh - 0.014), d_out), PANEL_NORM, r=0.008, h=0.011, paint="rubber")
        part.screw(panel_pt(cx + sx * (hw - 0.012), cy + (hh - 0.012), d_out), PANEL_NORM, r=0.0036)

    # Return active screen corners [TL, TR, BR, BL]
    return frame_ring(hsw, hsh, d_in + 0.001)


def add_standby_dial(panel_part, dials_part, name, cx, cy, r, needle_part_name=None):
    """Add circular printed face + 3D bevelled bezel + 4 screws + live needle (or ball/compass)."""
    n = 24
    # Printed circular dial face
    ring_f = []
    uvs = []
    for k in range(n):
        ang = k / n * math.tau
        sa, ca = math.sin(ang), math.cos(ang)
        ring_f.append(panel_pt(cx + r * sa, cy + r * ca, 0.002))
        uvs.append(reg_uv(DIALS_UV[name], 0.5 + 0.48 * sa, 0.5 - 0.48 * ca))
    dials_part.quad(ring_f, None, PANEL_NORM, uvs=uvs)
    # 3D stepped metallic bezel ring
    for k in range(n):
        m = (k + 1) % n
        a0, a1 = k / n * math.tau, m / n * math.tau
        s0, c0, s1, c1 = math.sin(a0), math.cos(a0), math.sin(a1), math.cos(a1)
        p_in0 = panel_pt(cx + r * 0.98 * s0, cy + r * 0.98 * c0, 0.003)
        p_in1 = panel_pt(cx + r * 0.98 * s1, cy + r * 0.98 * c1, 0.003)
        p_pk0 = panel_pt(cx + r * 1.07 * s0, cy + r * 1.07 * c0, 0.014)
        p_pk1 = panel_pt(cx + r * 1.07 * s1, cy + r * 1.07 * c1, 0.014)
        p_ex0 = panel_pt(cx + r * 1.15 * s0, cy + r * 1.15 * c0, 0.001)
        p_ex1 = panel_pt(cx + r * 1.15 * s1, cy + r * 1.15 * c1, 0.001)
        dials_part.quad([p_in0, p_in1, p_pk1, p_pk0], "bezel", PANEL_NORM)
        dials_part.quad([p_pk0, p_pk1, p_ex1, p_ex0], "worn_edge", (s0, c0, -0.3))
    # 4 corner mounting screws
    for ang_d in (45, 135, 225, 315):
        rad = math.radians(ang_d)
        dials_part.screw(panel_pt(cx + r * 1.17 * math.sin(rad), cy + r * 1.17 * math.cos(rad), 0.002), PANEL_NORM, r=0.0026)

    if needle_part_name is None:
        return None
    piv = panel_pt(cx, cy, 0.009)
    np_part = Part(needle_part_name, pivot=piv, axis=(0.0, -SIN_T, COS_T), limits=(-180.0, 180.0))
    # White tapered needle + central hub cap
    w = r * 0.065
    np_part.quad([
        panel_pt(cx - w, cy - r * 0.22, 0.009),
        panel_pt(cx - w * 0.7, cy + r * 0.62, 0.009),
        panel_pt(cx, cy + r * 0.86, 0.009),
        panel_pt(cx + w * 0.7, cy + r * 0.62, 0.009),
        panel_pt(cx + w, cy - r * 0.22, 0.009),
    ], "needle", PANEL_NORM)
    np_part.tube(panel_pt(cx, cy, 0.004), panel_pt(cx, cy, 0.013), r * 0.14, "black_matte", sides=8)
    return np_part


def build_panel_and_instruments():
    """Main instrument panel, sculpted glare shield, 4 live MFDs, standby row & CAP."""
    panel = Part("panel")
    dials = Part("dials")
    live_parts = []
    screen_parts = []

    X_L_PAN = CX - 0.94   # -1.55 (meets left A-pillar cleanly)
    X_R_PAN = CX + 0.94   # +0.33 (meets right A-pillar cleanly)
    Y_TOP = -0.265
    Y_BOT = -0.665

    # Main tilted instrument panel front plate + enclosed backing box so no light leaks underneath
    p_tl = panel_pt(X_L_PAN, Y_TOP)
    p_tr = panel_pt(X_R_PAN, Y_TOP)
    p_br = panel_pt(X_R_PAN, Y_BOT)
    p_bl = panel_pt(X_L_PAN, Y_BOT)
    panel.quad_region([p_tl, p_tr, p_br, p_bl], METAL_UV, PANEL_NORM, uv_box=(0, 0, 1, 0.45))
    # Lower knee/chin shroud curving forward from Y_BOT to firewall z=0.86
    panel.quad([p_bl, p_br, (X_R_PAN, Y_BOT - 0.02, 0.86), (X_L_PAN, Y_BOT - 0.02, 0.86)], "charcoal", (0, -1, -0.2))
    # Side panel lower cheek trim tucked below quarter-window sill (no slab sticking up past glare shield!)
    for side, xp, xw in ((-1, X_L_PAN, XL), (1, X_R_PAN, XR)):
        panel.quad([panel_pt(xp, -0.34), panel_pt(xp, Y_BOT), (xw, Y_BOT, 0.48), (xw, SILL_Y, 0.44)],
                   "frame_dark", (side * 0.3, 0, -0.95))

    # --- SCULPTED NON-REFLECTIVE GLARE SHIELD & EYEBROW WARNING PANELS ---
    # Profile from nearest pilot lip (z=0.525, y=-0.262) over padded crest (z=0.59, y=-0.246)
    # sloping gently forward down to windscreen gasket (z=0.86, y=-0.34)!
    glare_prof = [
        (0.555, -0.278),
        (0.528, -0.264),
        (0.525, -0.252),
        (0.545, -0.244),
        (0.605, -0.246),
        (0.710, -0.276),
        (0.860, -0.340),
    ]
    n_x = 14
    xs = [X_L_PAN + (X_R_PAN - X_L_PAN) * i / n_x for i in range(n_x + 1)]
    # Slight arched crown over each pilot station, lower in the middle for better forward sight
    def crown(x):
        dist_p = abs(x - 0.0)
        dist_cp = abs(x - CPX)
        d = min(dist_p, dist_cp)
        return 0.006 * max(0.0, 1.0 - (d / 0.45) ** 2) - 0.012 * max(0.0, (abs(x - CX) - 0.72) / 0.22)

    for j in range(len(glare_prof) - 1):
        z0, y0 = glare_prof[j]
        z1, y1 = glare_prof[j + 1]
        for i in range(n_x):
            xa, xb = xs[i], xs[i + 1]
            pa = (xa, y0 + crown(xa), z0)
            pb = (xb, y0 + crown(xb), z0)
            pc = (xb, y1 + crown(xb), z1)
            pd = (xa, y1 + crown(xa), z1)
            n_est = v_unit((0.0, z1 - z0, -(y1 - y0)))
            if j == 0:
                n_est = (0.0, -0.8, -0.6)
            u0, u1 = i / n_x, (i + 1) / n_x
            v0, v1 = j / (len(glare_prof) - 1), (j + 1) / (len(glare_prof) - 1)
            panel.quad_region([pa, pb, pc, pd], GLARE_UV, n_est, uv_box=(u0, v0, u1, v1))
    # Close left & right ends of glare shield cleanly
    for side, x_end in ((-1, X_L_PAN), (1, X_R_PAN)):
        pts = [(x_end, y + crown(x_end), z) for z, y in glare_prof]
        panel.quad(pts, "rubber", (side, 0, 0))
    # Flush louvred windscreen defroster vent slots sitting cleanly IN the sloped glare shield surface
    # Slope between (z=0.71, y=-0.276) and (z=0.86, y=-0.340): dy/dz = -0.427
    vent_n = v_unit((0.0, 0.15, 0.064))
    vent_fwd = v_unit((0.0, -0.064, 0.15))
    for i in range(14):
        vx = X_L_PAN + 0.14 + i * (X_R_PAN - X_L_PAN - 0.28) / 13.0
        vy = -0.276 - (0.77 - 0.71) * 0.427 + crown(vx)
        panel.box((vx, vy + 0.001, 0.77), (0.032, 0.0018, 0.026), "rubber", axes=((1, 0, 0), vent_n, vent_fwd))
        for lz in (-0.012, 0.0, 0.012):
            panel.box((vx, vy + 0.0028 - lz * 0.427, 0.77 + lz), (0.026, 0.0012, 0.0025), "gunmetal",
                      axes=((1, 0, 0), vent_n, vent_fwd))
    # Row of screws along the glare shield lower retaining strip
    for i in range(15):
        sx = X_L_PAN + 0.08 + i * (X_R_PAN - X_L_PAN - 0.16) / 14.0
        panel.screw((sx, -0.268 + crown(sx), 0.526), (0, -0.2, -0.98), r=0.0035)

    # Master Warning / Caution Eyebrow Annunciator Panels (angled clearly toward pilot eyes under glare lip!)
    for ex_c in (0.02, CPX - 0.02):
        ehw = 0.205
        ey_t, ey_b = -0.262, -0.302
        ez_t, ez_b = 0.542, 0.550
        panel.box((ex_c, (ey_t + ey_b) * 0.5, ez_b + 0.014), (ehw + 0.014, 0.024, 0.016), "bezel")
        panel.quad_region([
            (ex_c - ehw, ey_t, ez_t), (ex_c + ehw, ey_t, ez_t),
            (ex_c + ehw, ey_b, ez_b), (ex_c - ehw, ey_b, ez_b),
        ], EYEBROW_UV, (0, 0.20, -0.98), mat="light_red")
        # Two red/hazard-bordered Fire T-handles flanking the pilot eyebrow!
        for fs in (-1, 1):
            fx = ex_c + fs * (ehw + 0.036)
            panel.box((fx, -0.282, 0.556), (0.022, 0.020, 0.014), "hazard_yel")
            panel.box((fx, -0.282, 0.544), (0.016, 0.012, 0.009), "red_guard")

    # --- FOUR LIVE MULTIFUNCTION DISPLAYS (MFDs) ---
    # 2 in front of pilot (outboard PFD = screen_main, inboard Map/Eng = screen_left)
    # 2 in front of co-pilot (inboard EICAS = screen_right, outboard PFD = screen_lower)
    mfd_specs = [
        ("screen_main",  0.145,  -0.425),
        ("screen_left", -0.105,  -0.425),
        ("screen_right", -1.115, -0.425),
        ("screen_lower", -1.365, -0.425),
    ]
    for sname, mx, my in mfd_specs:
        corners = add_mfd_bezel(panel, mx, my)
        sp = Part(sname, is_screen=True)
        # Active screen quad: UV runs (0,0) top-left -> (1,1) bottom-right
        sp.quad(corners, None, PANEL_NORM, mat="plain",
                uvs=[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
        screen_parts.append(sp)

    # --- CENTRAL STANDBY INSTRUMENT ROW + CAUTION/ADVISORY PANEL (CAP) ---
    # Located cleanly between x = -0.98 and x = -0.24 so pilot sees standby flight dials & CAP!
    # Row 1 (y = -0.358): Airspeed, Standby Attitude Ball, Altimeter, VSI, Torque, Rotor NR
    standby_row1 = [
        ("speed",  "live_speed_1",  -0.315, -0.358, 0.036),
        ("height", "live_height_1", -0.535, -0.358, 0.036),
        ("climb",  "live_climb_1",  -0.635, -0.358, 0.034),
        ("torque", "live_torque_1", -0.735, -0.358, 0.034),
        ("rotor",  "live_rotor_1",  -0.835, -0.358, 0.034),
        ("clock",  None,            -0.930, -0.358, 0.032),
    ]
    for dname, lname, dx, dy, dr in standby_row1:
        lp = add_standby_dial(panel, dials, dname, dx, dy, dr, lname)
        if lp:
            live_parts.append(lp)

    # Standby Attitude Ball (3D rotating sphere at x = -0.425, y = -0.358)
    bx, by, br = -0.425, -0.358, 0.042
    # Deep cylindrical housing + bezel + orange miniature aircraft reference
    for k in range(24):
        m = (k + 1) % 24
        a0, a1 = k / 24 * math.tau, m / 24 * math.tau
        s0, c0, s1, c1 = math.sin(a0), math.cos(a0), math.sin(a1), math.cos(a1)
        p0 = panel_pt(bx + br * 0.96 * s0, by + br * 0.96 * c0, 0.002)
        p1 = panel_pt(bx + br * 0.96 * s1, by + br * 0.96 * c1, 0.002)
        p2 = panel_pt(bx + br * 1.12 * s1, by + br * 1.12 * c1, 0.016)
        p3 = panel_pt(bx + br * 1.12 * s0, by + br * 1.12 * c0, 0.016)
        dials.quad([p0, p1, p2, p3], "bezel", PANEL_NORM)
    # Fixed amber horizon wings in front of the ball
    dials.box(panel_pt(bx - 0.018, by, 0.014), (0.011, 0.0022, 0.002), "amber_led", axes=((1, 0, 0), PANEL_UP, PANEL_NORM))
    dials.box(panel_pt(bx + 0.018, by, 0.014), (0.011, 0.0022, 0.002), "amber_led", axes=((1, 0, 0), PANEL_UP, PANEL_NORM))
    dials.box(panel_pt(bx, by, 0.014), (0.003, 0.003, 0.002), "amber_led", axes=((1, 0, 0), PANEL_UP, PANEL_NORM))
    ball_piv = panel_pt(bx, by, -0.022)
    ball = Part("live_ball_1", pivot=ball_piv)
    def ball_uv(fi, fj, d):
        # Map pitch (-Y..+Y) to V in BALL_UV, facing -Z (pilot) at centre U=0.5
        pitch = math.asin(max(-1.0, min(1.0, d[1])))
        v = 0.5 - pitch / math.pi
        az = math.atan2(d[0], -d[2])
        u = 0.5 + az / math.tau
        return reg_uv(BALL_UV, max(0.02, min(0.98, u)), max(0.02, min(0.98, v)))
    ball.sphere(ball_piv, br * 0.90, "charcoal", stacks=12, slices=16, uv_fn=ball_uv)
    live_parts.append(ball)

    # Row 2 (y = -0.468): Standby Radar Altimeter, Standby HSI Compass, and Master CAP grid!
    lp_rad = add_standby_dial(panel, dials, "radar", -0.315, -0.468, 0.036, "live_radar_1")
    live_parts.append(lp_rad)
    # Rotating HSI compass card at x = -0.425, y = -0.468
    hx, hy, hr = -0.425, -0.468, 0.042
    add_standby_dial(panel, dials, "compass", hx, hy, hr, None)
    # Replace face with rotating live_compass_1 disc
    comp_piv = panel_pt(hx, hy, 0.006)
    comp = Part("live_compass_1", pivot=comp_piv, axis=(0.0, -SIN_T, COS_T), limits=(-180.0, 180.0))
    n_c = 24
    c_pts = [panel_pt(hx + hr * 0.94 * math.sin(k / n_c * math.tau),
                      hy + hr * 0.94 * math.cos(k / n_c * math.tau), 0.006) for k in range(n_c)]
    c_uvs = [reg_uv(DIALS_UV["compass"], 0.5 + 0.48 * math.sin(k / n_c * math.tau),
                    0.5 - 0.48 * math.cos(k / n_c * math.tau)) for k in range(n_c)]
    comp.quad(c_pts, None, PANEL_NORM, uvs=c_uvs)
    live_parts.append(comp)
    # Fixed white lubber triangle on top of HSI bezel
    dials.box(panel_pt(hx, hy + hr * 0.98, 0.015), (0.004, 0.006, 0.003), "white_ink", axes=((1, 0, 0), PANEL_UP, PANEL_NORM))

    # Central Caution/Advisory Panel (CAP) beside standby dials (placed 2 mm proud of bezel box so all 24 capsules show!)
    cap_tl = panel_pt(-0.96, -0.422, 0.015)
    cap_tr = panel_pt(-0.50, -0.422, 0.015)
    cap_br = panel_pt(-0.50, -0.542, 0.015)
    cap_bl = panel_pt(-0.96, -0.542, 0.015)
    panel.box(panel_pt(-0.73, -0.482, 0.006), (0.240, 0.068, 0.007), "bezel", axes=((1, 0, 0), PANEL_UP, PANEL_NORM))
    panel.quad_region([cap_tl, cap_tr, cap_br, cap_bl], CAP_UV, PANEL_NORM, mat="light_green")

    # --- LOWER SUB-PANEL SWITCHES, PARKING BRAKE, HOIST ARM & DIMMERS ---
    for px_base in (-0.21, -1.43):
        # 6 toggle switches + 2 red guarded switches + 2 rotary dimmers under each pilot's MFDs
        for i in range(6):
            sx = px_base + 0.03 + i * 0.052
            panel.toggle_switch(panel_pt(sx, -0.585, 0.003), PANEL_NORM, PANEL_UP,
                                tilt=0.35 if i % 2 == 0 else -0.30, guarded=(i in (0, 5)))
        for rx in (px_base + 0.36, px_base + 0.42):
            panel.rotary_knob(panel_pt(rx, -0.585, 0.003), PANEL_NORM, r=0.012, h=0.015, paint="rubber")
    # Parking brake T-handle below central CAP
    pb_base = panel_pt(-0.42, -0.60, 0.005)
    pb_out = panel_pt(-0.42, -0.60, 0.048)
    panel.tube(pb_base, pb_out, 0.007, "steel", sides=8)
    panel.tube(v_add(pb_out, (-0.032, 0, 0)), v_add(pb_out, (0.032, 0, 0)), 0.011, "hazard_yel", sides=8)

    return [panel, dials] + live_parts + screen_parts


# ==============================================================================
# 4. CENTRE RADIO PEDESTAL & OVERHEAD SWITCH / ENGINE LEVER CONSOLE
# ==============================================================================

def build_consoles():
    """Centre avionics/radio pedestal between seats + full overhead switch & dual engine PCL console."""
    c = Part("consoles")

    # --- A. CENTRE RADIO / AVIONICS PEDESTAL (x = CX - 0.19 .. CX + 0.19 = -0.80 .. -0.42) ---
    pw = 0.19
    # Forward angled stack (meets lower panel at z=0.58) -> aft level radio pedestal (z=-0.62)
    # Side walls of pedestal down to floor
    ped_prof = [
        (0.58, -0.53),
        (0.32, -0.56),
        (-0.62, -0.60),
    ]
    for side in (-1, 1):
        xs = CX + side * pw
        for (z0, y0), (z1, y1) in zip(ped_prof, ped_prof[1:]):
            c.quad([(xs, y0, z0), (xs, y1, z1), (xs, FLOOR_Y, z1), (xs, FLOOR_Y, z0)], "frame_dark", (side, 0, 0))
        # Worn metallic edge trim rails along top edges of pedestal
        for (z0, y0), (z1, y1) in zip(ped_prof, ped_prof[1:]):
            c.tube((xs, y0, z0), (xs, y1, z1), 0.010, "worn_edge", sides=6)
    # Rear vertical face of pedestal
    c.quad([(CX - pw, -0.60, -0.62), (CX + pw, -0.60, -0.62),
            (CX + pw, FLOOR_Y, -0.62), (CX - pw, FLOOR_Y, -0.62)], "charcoal", (0, 0, -1))
    # Front face closing under instrument panel
    c.quad([(CX - pw, -0.53, 0.58), (CX + pw, -0.53, 0.58),
            (CX + pw, FLOOR_Y, 0.58), (CX - pw, FLOOR_Y, 0.58)], "charcoal", (0, 0, 1))
    # Top radio faceplates mapped to PEDESTAL_UV!
    # Forward inclined bay (UHF/VHF/FM/NAV)
    n_fwd = v_unit((0.0, 0.26, -0.03))
    c.quad_region([(CX - pw + 0.01, -0.53, 0.58), (CX + pw - 0.01, -0.53, 0.58),
                   (CX + pw - 0.01, -0.56, 0.32), (CX - pw + 0.01, -0.56, 0.32)],
                  PEDESTAL_UV, n_fwd, uv_box=(0.0, 0.0, 1.0, 0.26))
    # Main horizontal radio/AFCS/Hoist bay
    n_main = v_unit((0.0, 0.94, -0.04))
    c.quad_region([(CX - pw + 0.01, -0.56, 0.32), (CX + pw - 0.01, -0.56, 0.32),
                   (CX + pw - 0.01, -0.60, -0.62), (CX - pw + 0.01, -0.60, -0.62)],
                  PEDESTAL_UV, n_main, uv_box=(0.0, 0.26, 1.0, 1.0))
    # 3D radio frequency knobs, toggle switches & intercom controls along the pedestal!
    for idx, rz in enumerate((0.46, 0.20, 0.02, -0.16, -0.34, -0.50)):
        ry = -0.53 - (0.58 - rz) * 0.058
        c.rotary_knob((CX + 0.13, ry, rz), (0, 1, 0), r=0.012, h=0.016, paint="rubber")
        c.rotary_knob((CX - 0.06, ry, rz), (0, 1, 0), r=0.012, h=0.016, paint="rubber")
        c.toggle_switch((CX + 0.04, ry, rz), (0, 1, 0), (0, 0, 1), tilt=0.25 if idx % 2 else -0.25, guarded=(idx == 4))
    # Pedestal side screws
    for side in (-1, 1):
        for sz in (0.48, 0.20, -0.08, -0.36, -0.56):
            c.screw((CX + side * (pw + 0.001), -0.64, sz), (side, 0, 0), r=0.0038)

    # --- B. FULL OVERHEAD CONSOLE WITH SWITCH BANKS & DUAL ENGINE POWER CONTROL LEVERS ---
    # Raised cleanly to match Y_WS_TOP=+0.265 / ROOF_C=+0.375 so leaning head stays completely clear!
    ow = 0.32
    ov_front = (0.35, 0.245)
    ov_mid = (0.02, 0.270)
    ov_aft = (-0.68, 0.305)
    ov_top = 0.382

    # Side walls of overhead console box
    for side in (-1, 1):
        xs = CX + side * ow
        c.quad([(xs, ov_top, ov_front[0]), (xs, ov_top, ov_aft[0]),
                (xs, ov_aft[1], ov_aft[0]), (xs, ov_mid[1], ov_mid[0]), (xs, ov_front[1], ov_front[0])],
               "frame_dark", (side, 0, 0))
        c.tube((xs, ov_front[1], ov_front[0]), (xs, ov_mid[1], ov_mid[0]), 0.010, "worn_edge", sides=6)
        c.tube((xs, ov_mid[1], ov_mid[0]), (xs, ov_aft[1], ov_aft[0]), 0.010, "worn_edge", sides=6)
    # Front and rear faces of overhead console
    c.quad([(CX - ow, ov_top, ov_front[0]), (CX + ow, ov_top, ov_front[0]),
            (CX + ow, ov_front[1], ov_front[0]), (CX - ow, ov_front[1], ov_front[0])], "black_matte", (0, 0, 1))
    c.quad([(CX - ow, ov_top, ov_aft[0]), (CX + ow, ov_top, ov_aft[0]),
            (CX + ow, ov_aft[1], ov_aft[0]), (CX - ow, ov_aft[1], ov_aft[0])], "charcoal", (0, 0, -1))
    # Forward angled switch panel (UV oriented so pilot looking UP reads upright left-to-right!)
    n_ovf = v_unit((0.0, -0.33, -0.025))
    c.quad_region([(CX - ow + 0.01, ov_front[1], ov_front[0]), (CX + ow - 0.01, ov_front[1], ov_front[0]),
                   (CX + ow - 0.01, ov_mid[1], ov_mid[0]), (CX - ow + 0.01, ov_mid[1], ov_mid[0])],
                  OVERHEAD_UV, n_ovf, uv_box=(0.0, 0.0, 1.0, 0.25))
    # Main overhead switch & circuit-breaker panel
    n_ovm = v_unit((0.0, -0.70, -0.035))
    c.quad_region([(CX - ow + 0.01, ov_mid[1], ov_mid[0]), (CX + ow - 0.01, ov_mid[1], ov_mid[0]),
                   (CX + ow - 0.01, ov_aft[1], ov_aft[0]), (CX - ow + 0.01, ov_aft[1], ov_aft[0])],
                  OVERHEAD_UV, n_ovm, uv_box=(0.0, 0.25, 1.0, 1.0))

    # --- TWIN ENGINE POWER CONTROL LEVERS (PCL #1 & PCL #2) IN SLOTTED QUADRANTS ---
    for side in (-1, 1):
        lx = CX + side * 0.055
        c.box((lx, 0.244, 0.21), (0.022, 0.016, 0.092), "gunmetal")
        c.box((lx, 0.228, 0.21), (0.008, 0.004, 0.080), "rubber")
        p_top = (lx, 0.250, 0.24)
        p_grip = (lx, 0.172, 0.275)
        c.tube(p_top, p_grip, 0.0065, "steel", sides=8)
        c.tube((lx - 0.025, p_grip[1], p_grip[2]), (lx + 0.025, p_grip[1], p_grip[2]), 0.0125, "rubber", sides=10)
        c.tube((lx - 0.009, p_grip[1], p_grip[2]), (lx + 0.009, p_grip[1], p_grip[2]), 0.0132, "hazard_yel", sides=10)
        fx = CX + side * 0.145
        c.box((fx, 0.248, 0.23), (0.014, 0.012, 0.058), "bezel")
        c.tube((fx, 0.250, 0.23), (fx, 0.206, 0.245), 0.005, "steel", sides=6)
        c.box((fx, 0.203, 0.248), (0.015, 0.009, 0.009), "red_guard")

    # --- ROWS OF 3D OVERHEAD TOGGLE SWITCHES, GUARDS, DIMMERS & CIRCUIT BREAKERS ---
    for row_i, oz in enumerate((-0.04, -0.17, -0.31, -0.45, -0.58)):
        oy = 0.270 + (0.02 - oz) * (0.035 / 0.70)
        for col_i in range(7):
            ox = CX - 0.25 + col_i * (0.50 / 6.0)
            if row_i == 4:
                c.tube((ox, oy, oz), (ox, oy - 0.014, oz), 0.006, "white_ink" if col_i % 3 else "rubber", sides=6)
            elif row_i == 3 and col_i in (0, 1, 5, 6):
                c.rotary_knob((ox, oy, oz), (0, -1, 0), r=0.011, h=0.015, paint="rubber")
            else:
                c.toggle_switch((ox, oy, oz), (0, -1, -0.05), (0, 0, 1),
                                tilt=0.35 if (row_i + col_i) % 2 == 0 else -0.30,
                                guarded=(row_i == 0 and col_i in (0, 6)))
    # Dual overhead cockpit map spotlights
    for side in (-1, 1):
        c.tube((CX + side * 0.26, 0.260, 0.28), (CX + side * 0.26, 0.228, 0.26), 0.015, "gunmetal", sides=8, r2=0.011)
        c.tube((CX + side * 0.26, 0.228, 0.26), (CX + side * 0.26, 0.225, 0.258), 0.009, "white_ink", sides=8, mat="light_white")

    return c


# ==============================================================================
# 5. SEATS, ANTI-TORQUE PEDALS, PILOT LEGS, CONTROLS + HANDS/ARMS, CO-PILOT
# ==============================================================================

def add_seat_frame(part, sx):
    """Armoured helicopter crashworthy seat with cushion, backrest, headrest, and 4-point harness."""
    # Seat pan
    part.box((sx, -0.78, -0.15), (0.24, 0.045, 0.24), "frame_dark")
    part.box((sx, -0.73, -0.14), (0.22, 0.035, 0.22), "seat_cloth", region=SEAT_UV)
    # Side armour bolsters
    for s in (-1, 1):
        part.box((sx + s * 0.235, -0.58, -0.24), (0.025, 0.22, 0.14), "frame_dark")
        part.tube((sx + s * 0.235, -0.37, -0.34), (sx + s * 0.235, -0.37, -0.12), 0.014, "rubber", sides=6)
    # Backrest & cushioned pad (positioned behind pilot head/shoulders, z = -0.37)
    part.box((sx, -0.36, -0.40), (0.24, 0.36, 0.045), "frame_dark")
    part.box((sx, -0.36, -0.35), (0.21, 0.32, 0.028), "seat_cloth", region=SEAT_UV)
    # Contoured rounded headrest cushion + metal shell + harness pass-through bar
    part.box((sx, -0.01, -0.395), (0.135, 0.088, 0.032), "frame_dark")
    part.sphere((sx, -0.01, -0.355), (0.128, 0.086, 0.038), "seat_cloth", stacks=8, slices=12)
    part.tube((sx - 0.11, -0.092, -0.345), (sx + 0.11, -0.092, -0.345), 0.010, "gunmetal", sides=6)
    # Tubular seat crash-attenuation rails down to floor
    for s in (-1, 1):
        part.tube((sx + s * 0.19, FLOOR_Y, -0.41), (sx + s * 0.19, -0.04, -0.41), 0.016, "gunmetal", sides=8)
        part.tube((sx + s * 0.18, FLOOR_Y, -0.05), (sx + s * 0.18, -0.78, -0.05), 0.014, "gunmetal", sides=6)
        # Shoulder harness webbing straps + brushed steel adjuster buckles
        part.box((sx + s * 0.105, -0.24, -0.315), (0.024, 0.22, 0.008), "webbing")
        part.box((sx + s * 0.105, -0.16, -0.308), (0.030, 0.018, 0.006), "steel")


def build_pedals_and_own_seat():
    """Pilot seat back/headrest/straps + anti-torque rudder pedals + pilot thighs/boots/kneeboard."""
    seat = Part("own_seat")
    add_seat_frame(seat, 0.0)

    # Anti-torque rudder pedals (pilot + co-pilot)
    for sx in (0.0, CPX):
        for ps in (-1, 1):
            px = sx + ps * 0.145
            # Linkage shaft rising from floor
            seat.tube((px, FLOOR_Y, 0.72), (px, -0.84, 0.74), 0.014, "gunmetal", sides=6)
            # Cast ribbed aluminium pedal plate + toe stirrup
            seat.box((px, -0.85, 0.72), (0.052, 0.072, 0.012), "steel")
            seat.box((px, -0.92, 0.69), (0.055, 0.010, 0.035), "worn_edge")
            for ry in (-0.89, -0.85, -0.81):
                seat.box((px, ry, 0.708), (0.044, 0.006, 0.004), "rubber")

    # Pilot thighs, knees, shins, boots & right-thigh kneeboard with checklist!
    legs = Part("own_legs")
    for s in (-1, 1):
        # Thigh from hip (-0.66, -0.16) forward to knee (-0.54, +0.34)
        legs.loft_tubes(
            [(s * 0.125, -0.66, -0.18), (s * 0.138, -0.58, 0.08), (s * 0.145, -0.55, 0.34),
             (s * 0.145, -0.70, 0.50), (s * 0.145, -0.88, 0.62)],
            [(0.092, 0.082), (0.086, 0.076), (0.072, 0.070), (0.062, 0.062), (0.054, 0.054)],
            "green_suit", sides=10, region=SUIT_UV,
        )
        # Black leather flight boot resting on anti-torque pedal
        legs.loft_tubes(
            [(s * 0.145, -0.92, 0.60), (s * 0.145, -0.96, 0.65), (s * 0.145, -0.92, 0.73)],
            [(0.052, 0.052), (0.054, 0.045), (0.048, 0.036)],
            "boot_black", sides=8,
        )
    # Right-thigh kneeboard with strap and crisp checklist card (like ref/fighter/panel.png!)
    kb_c = (0.145, -0.492, 0.14)
    legs.box(kb_c, (0.074, 0.007, 0.105), "black_matte")
    legs.box((0.145, -0.483, 0.232), (0.036, 0.008, 0.014), "steel")  # clipboard clip
    legs.quad_region([
        (0.082, -0.484, 0.232), (0.208, -0.484, 0.232),
        (0.208, -0.484, 0.048), (0.082, -0.484, 0.048),
    ], KNEE_UV, (0, 1, 0))
    # Elastic kneeboard leg strap
    legs.tube((0.068, -0.50, 0.14), (0.222, -0.50, 0.14), 0.008, "rubber", sides=6)

    return [seat, legs]


def add_gloved_hand_and_forearm(part, grip_pt, wrist_pt, elbow_pt, shoulder_pt, side_sign):
    """Sculpted gloved hand gripping a control + sleeved forearm extending seamlessly out of sight."""
    # Palm wrapped around grip
    part.sphere(v_add(grip_pt, (side_sign * 0.022, -0.006, -0.012)), (0.044, 0.050, 0.046), "glove_back", stacks=8, slices=10)
    # 4 curled leather-palm fingers wrapping front of grip
    for fi in range(4):
        fy = grip_pt[1] + 0.028 - fi * 0.019
        p_kn = (grip_pt[0] + side_sign * 0.036, fy, grip_pt[2] + 0.012)
        p_md = (grip_pt[0] + side_sign * 0.006, fy - 0.002, grip_pt[2] + 0.032)
        p_tp = (grip_pt[0] - side_sign * 0.022, fy - 0.005, grip_pt[2] + 0.018)
        part.loft_tubes([p_kn, p_md, p_tp], [0.0105, 0.0095, 0.0085], "glove_palm", sides=7)
    # Thumb resting naturally up on the grip/trim hat
    th0 = (grip_pt[0] + side_sign * 0.024, grip_pt[1] + 0.022, grip_pt[2] - 0.016)
    th1 = (grip_pt[0] - side_sign * 0.005, grip_pt[1] + 0.048, grip_pt[2] - 0.002)
    part.loft_tubes([th0, th1], [0.0125, 0.0105], "glove_palm", sides=7)
    # Glove gauntlet cuff + Velcro wrist strap
    part.loft_tubes([grip_pt, wrist_pt], [(0.040, 0.036), (0.045, 0.042)], "glove_back", sides=10)
    cuff = v_lerp(grip_pt, wrist_pt, 0.78)
    part.tube(cuff, v_lerp(grip_pt, wrist_pt, 0.94), 0.048, "rubber", sides=10)
    # Sleeved flight-suit forearm extending smoothly past elbow back to shoulder/body (never floating!)
    part.loft_tubes(
        [wrist_pt, v_lerp(wrist_pt, elbow_pt, 0.5), elbow_pt, shoulder_pt],
        [(0.048, 0.046), (0.058, 0.056), (0.068, 0.066), (0.082, 0.080)],
        "green_suit", sides=10, region=SUIT_UV,
    )


def build_controls_and_hands():
    """Live moving cyclic stick + right hand/forearm AND live collective lever + switch head + left hand/forearm."""
    # 1. Cyclic Stick (pivot matches existing dials.rs: (0.0, -1.0235, 0.42))
    spiv = (0.0, -1.0235, 0.42)
    stick = Part("stick", pivot=spiv, axis=(1.0, 0.0, 0.0), limits=(-14.0, 14.0),
                 axis2=(0.0, 0.0, 1.0), limits2=(-12.0, 12.0))
    # Accordion rubber dust boot at floor
    stick.loft_tubes(
        [(0.0, -1.05, 0.42), (0.0, -0.97, 0.42), (0.0, -0.91, 0.415), (0.0, -0.85, 0.41)],
        [0.068, 0.054, 0.044, 0.026], "rubber", sides=10,
    )
    # S-curved matte black cyclic shaft rising cleanly between pilot's knees (keeps all MFDs 100% clear!)
    grip_bot = (0.0, -0.505, 0.345)
    grip_top = (0.0, -0.372, 0.365)
    stick.loft_tubes(
        [(0.0, -0.86, 0.41), (0.0, -0.69, 0.38), (0.0, -0.56, 0.35), grip_bot],
        [0.017, 0.016, 0.016, 0.018], "black_matte", sides=10,
    )
    # Sculpted multi-hat cyclic grip head
    stick.loft_tubes([grip_bot, (0.0, -0.435, 0.355), grip_top], [(0.020, 0.024), (0.022, 0.026), (0.025, 0.028)], "rubber", sides=10)
    # Sloped grip head cap with 4-way trim hat, red release button, ICS trigger
    stick.box((0.0, -0.358, 0.372), (0.025, 0.019, 0.023), "black_matte")
    stick.tube((0.0, -0.350, 0.357), (0.0, -0.348, 0.343), 0.0085, "gunmetal", sides=8)  # 4-way hat
    stick.tube((-0.014, -0.352, 0.355), (-0.014, -0.352, 0.344), 0.006, "red_guard", sides=8)  # red trim release
    stick.box((0.0, -0.400, 0.388), (0.005, 0.015, 0.011), "steel")  # front trigger
    # Gloved right hand + sleeved right forearm moving with cyclic!
    add_gloved_hand_and_forearm(
        stick,
        grip_pt=(0.0, -0.430, 0.356),
        wrist_pt=(0.075, -0.475, 0.270),
        elbow_pt=(0.245, -0.585, 0.005),
        shoulder_pt=(0.240, -0.460, -0.260),
        side_sign=1.0,
    )

    # 2. Collective Lever (pivot matches dials.rs: (-0.325, -0.9235, -0.28))
    lpiv = (-0.325, -0.9235, -0.28)
    lever = Part("lever", pivot=lpiv, axis=(1.0, 0.0, 0.0), limits=(-24.0, 24.0))
    # Friction collar & rubber gaiter at base beside pilot seat
    lever.loft_tubes([(-0.325, -0.92, -0.26), (-0.325, -0.84, -0.18), (-0.325, -0.78, -0.10)],
                     [0.044, 0.036, 0.024], "rubber", sides=8)
    # Angled steel collective arm rising along left thigh
    col_mid = (-0.315, -0.59, 0.14)
    col_grip = (-0.305, -0.510, 0.265)
    col_head = (-0.302, -0.478, 0.338)
    lever.loft_tubes([(-0.325, -0.80, -0.12), col_mid, col_grip], [0.018, 0.018, 0.022], "black_matte", sides=10)
    # Ribbed rubber twist grip
    lever.tube(v_lerp(col_mid, col_grip, 0.45), col_grip, 0.024, "rubber", sides=10)
    # Compact, sculpted dark matte collective switch head box (searchlight, hoist, engine RPM, cargo release)
    lever.box(col_head, (0.032, 0.022, 0.036), "black_matte")
    lever.box(v_add(col_head, (0.0, 0.022, 0.0)), (0.028, 0.004, 0.031), "charcoal")
    for sx, sz, sc in ((-0.012, 0.011, "red_guard"), (0.011, 0.011, "hazard_yel"),
                       (-0.012, -0.011, "steel"), (0.011, -0.011, "gunmetal")):
        lever.tube(v_add(col_head, (sx, 0.025, sz)), v_add(col_head, (sx, 0.033, sz)), 0.0045, sc, sides=6)
    # Gloved left hand + sleeved left forearm wrapping cleanly over collective twist grip (zero clipping!)
    # Custom palm wrap centered over the angled grip tube so the glove wraps cleanly around it
    lg_c = (-0.306, -0.515, 0.232)
    lever.sphere(v_add(lg_c, (-0.014, 0.012, -0.006)), (0.046, 0.044, 0.052), "glove_back", stacks=8, slices=10)
    for fi in range(4):
        fz = lg_c[2] + 0.028 - fi * 0.019
        p_kn = (lg_c[0] - 0.028, lg_c[1] + 0.022, fz)
        p_md = (lg_c[0] + 0.010, lg_c[1] + 0.028, fz)
        p_tp = (lg_c[0] + 0.030, lg_c[1] + 0.004, fz)
        lever.loft_tubes([p_kn, p_md, p_tp], [0.0105, 0.0095, 0.0085], "glove_palm", sides=7)
    lever.loft_tubes([(lg_c[0] - 0.022, lg_c[1] + 0.012, lg_c[2] + 0.024),
                      (lg_c[0] + 0.008, lg_c[1] + 0.022, lg_c[2] + 0.048)], [0.012, 0.010], "glove_palm", sides=7)
    lw_pt = (-0.312, -0.562, 0.132)
    lever.loft_tubes([lg_c, lw_pt], [(0.042, 0.038), (0.046, 0.042)], "glove_back", sides=10)
    lever.tube(v_lerp(lg_c, lw_pt, 0.78), v_lerp(lg_c, lw_pt, 0.94), 0.048, "rubber", sides=10)
    lever.loft_tubes(
        [lw_pt, (-0.295, -0.592, 0.018), (-0.275, -0.612, -0.095), (-0.235, -0.460, -0.260)],
        [(0.048, 0.046), (0.058, 0.056), (0.068, 0.066), (0.082, 0.080)],
        "green_suit", sides=10, region=SUIT_UV,
    )

    return [stick, lever]


def build_copilot():
    """Detailed seated second pilot in left seat (x = CPX = -1.22): armoured seat, flight suit, vest,
    detailed HGU helmet with visor housing & boom mic, hands gripping co-pilot cyclic & collective."""
    cp = Part("copilot")
    add_seat_frame(cp, CPX)

    # Torso in sage-green Nomex flight suit (natural shoulder/chest proportions)
    cp.loft_tubes(
        [(CPX, -0.70, -0.17), (CPX, -0.54, -0.20), (CPX, -0.34, -0.21), (CPX, -0.19, -0.19), (CPX, -0.11, -0.18)],
        [(0.175, 0.122), (0.170, 0.116), (0.192, 0.118), (0.205, 0.110), (0.086, 0.076)],
        "green_suit", sides=12, region=SUIT_UV,
    )
    # Survival vest / harness straps + chest buckle + collar
    for s in (-1, 1):
        cp.box((CPX + s * 0.085, -0.34, -0.095), (0.026, 0.16, 0.014), "webbing")
        cp.box((CPX + s * 0.11, -0.42, -0.098), (0.048, 0.068, 0.022), "suit_dark")  # chest pockets
    cp.tube((CPX, -0.44, -0.088), (CPX, -0.44, -0.072), 0.030, "steel", sides=8)  # rotary harness buckle
    cp.tube((CPX, -0.12, -0.18), (CPX, -0.07, -0.17), 0.062, "suit_dark", sides=10)  # neck/collar

    # Co-pilot thighs, knees, shins, boots
    for s in (-1, 1):
        cp.loft_tubes(
            [(CPX + s * 0.115, -0.66, -0.15), (CPX + s * 0.130, -0.58, 0.10), (CPX + s * 0.135, -0.56, 0.34),
             (CPX + s * 0.135, -0.72, 0.50), (CPX + s * 0.135, -0.89, 0.62)],
            [(0.088, 0.078), (0.082, 0.072), (0.068, 0.065), (0.058, 0.058), (0.050, 0.050)],
            "green_suit", sides=10, region=SUIT_UV,
        )
        cp.loft_tubes(
            [(CPX + s * 0.135, -0.92, 0.60), (CPX + s * 0.135, -0.96, 0.66), (CPX + s * 0.135, -0.92, 0.73)],
            [(0.048, 0.048), (0.050, 0.042), (0.044, 0.034)],
            "boot_black", sides=8,
        )

    # Co-pilot cyclic stick & collective lever (so co-pilot's hands hold real controls!)
    cp.loft_tubes([(CPX, -1.04, 0.42), (CPX, -0.66, 0.38), (CPX, -0.42, 0.35), (CPX, -0.34, 0.36)],
                  [0.045, 0.016, 0.018, 0.022], "black_matte", sides=8)
    cp.loft_tubes([(CPX - 0.30, -0.90, -0.22), (CPX - 0.30, -0.58, 0.14), (CPX - 0.29, -0.48, 0.30)],
                  [0.032, 0.018, 0.024], "black_matte", sides=8)
    cp.box((CPX - 0.29, -0.45, 0.35), (0.038, 0.028, 0.044), "bezel")

    # Co-pilot arms & gloved hands on cyclic (right) and collective (left)
    add_gloved_hand_and_forearm(
        cp,
        grip_pt=(CPX, -0.39, 0.355),
        wrist_pt=(CPX + 0.08, -0.44, 0.26),
        elbow_pt=(CPX + 0.22, -0.52, 0.02),
        shoulder_pt=(CPX + 0.19, -0.24, -0.18),
        side_sign=1.0,
    )
    add_gloved_hand_and_forearm(
        cp,
        grip_pt=(CPX - 0.295, -0.51, 0.23),
        wrist_pt=(CPX - 0.295, -0.55, 0.12),
        elbow_pt=(CPX - 0.245, -0.54, -0.06),
        shoulder_pt=(CPX - 0.195, -0.24, -0.18),
        side_sign=-1.0,
    )

    # Co-pilot head & detailed HGU-56/P flight helmet (turned very slightly toward instruments/forward!)
    hc = (CPX, 0.015, -0.145)
    # Lower face & chin
    cp.sphere((CPX, -0.018, -0.125), (0.082, 0.095, 0.092), "skin_tone", stacks=8, slices=12)
    # Matte olive-grey helmet shell
    cp.sphere((CPX, 0.035, -0.155), (0.126, 0.132, 0.142), "helmet", stacks=12, slices=16)
    # Sleek rounded brow visor cover hugging the helmet dome + flush NVG mount plate + visor track knob!
    cp.sphere((CPX, 0.088, -0.082), (0.106, 0.056, 0.072), "helmet_trim", stacks=8, slices=12)
    cp.box((CPX, 0.100, -0.022), (0.015, 0.020, 0.008), "steel")  # flush NVG mount plate on brow
    cp.sphere((CPX, 0.144, -0.088), (0.012, 0.012, 0.018), "rubber", stacks=5, slices=6)  # visor lock knob
    # Ear cup bulges
    for s in (-1, 1):
        cp.sphere((CPX + s * 0.120, 0.005, -0.150), (0.032, 0.056, 0.054), "helmet_trim", stacks=6, slices=8)
    # Glossy dark tinted flight visor (`visor` material for realistic sky reflection!)
    cp.sphere((CPX, 0.020, -0.075), (0.108, 0.064, 0.074), "visor_dark", stacks=8, slices=12, mat="visor")
    # Articulated boom microphone + coiled comms cord going to shoulder
    cp.loft_tubes(
        [(CPX - 0.125, -0.015, -0.135), (CPX - 0.095, -0.048, -0.045), (CPX - 0.015, -0.052, -0.018)],
        [0.005, 0.004, 0.004], "black_matte", sides=6,
    )
    cp.sphere((CPX - 0.005, -0.052, -0.015), (0.016, 0.012, 0.014), "rubber", stacks=5, slices=6)  # mic foam muff
    cp.loft_tubes(
        [(CPX + 0.105, -0.045, -0.185), (CPX + 0.145, -0.16, -0.22), (CPX + 0.165, -0.32, -0.17)],
        [0.007, 0.007, 0.007], "rubber", sides=6,
    )
    return cp


# ==============================================================================
# 6. GLB EXPORT & 2,000-RAY CLOSED-SHELL / BACKFACE VALIDATION
# ==============================================================================

def write_glb(path, parts):
    blob = bytearray()
    views, accessors, nodes, meshes = [], [], [], []

    def store(data, **meta):
        blob.extend(bytes(-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        accessors.append({"bufferView": len(views) - 1, **meta})
        return len(accessors) - 1

    def quant(val, lim):
        return max(-lim, min(lim, int(round(val * lim))))

    total_tris = 0
    for p in parts:
        # Mirror X for glTF axes (Model::read mirrors X back and flips winding!)
        piv = (-p.pivot[0], p.pivot[1], p.pivot[2])
        node = {
            "name": p.name,
            "translation": [round(piv[0], 5), round(piv[1], 5), round(piv[2], 5)],
            "extras": {"size": REACH},
        }
        if p.axis is not None:
            node["extras"]["axis"] = [-p.axis[0], p.axis[1], p.axis[2]]
            node["extras"]["min_deg"] = p.limits[0]
            node["extras"]["max_deg"] = p.limits[1]
        if p.axis2 is not None:
            node["extras"]["axis2"] = [-p.axis2[0], p.axis2[1], p.axis2[2]]
            node["extras"]["min2_deg"] = p.limits2[0]
            node["extras"]["max2_deg"] = p.limits2[1]

        prims = []
        for mat, (verts, _, idx) in p.lists.items():
            if not idx:
                continue
            # Swap winding for glTF X-mirror (Model::read swaps it back!)
            flipped = [idx[i + k] for i in range(0, len(idx), 3) for k in (0, 2, 1)]
            pos_buf = b"".join(
                struct.pack("<3h", quant(-q[0] / REACH, 32767), quant(q[1] / REACH, 32767), quant(q[2] / REACH, 32767))
                for q, _, _ in verts
            )
            nrm_buf = b"".join(
                struct.pack("<3b", quant(-n[0], 127), quant(n[1], 127), quant(n[2], 127))
                for _, n, _ in verts
            )
            uv_buf = b"".join(
                struct.pack("<2H", max(0, min(65535, int(round(uv[0] * 65535)))),
                            max(0, min(65535, int(round(uv[1] * 65535)))))
                for _, _, uv in verts
            )
            attrs = {
                "POSITION": store(pos_buf, componentType=5122, normalized=True, count=len(verts), type="VEC3"),
                "NORMAL": store(nrm_buf, componentType=5120, normalized=True, count=len(verts), type="VEC3"),
                "TEXCOORD_0": store(uv_buf, componentType=5123, normalized=True, count=len(verts), type="VEC2"),
            }
            if len(verts) < 65535:
                ibuf = struct.pack(f"<{len(flipped)}H", *flipped)
                i_acc = store(ibuf, componentType=5123, count=len(flipped), type="SCALAR")
            else:
                ibuf = struct.pack(f"<{len(flipped)}I", *flipped)
                i_acc = store(ibuf, componentType=5125, count=len(flipped), type="SCALAR")
            prims.append({"attributes": attrs, "indices": i_acc, "material": MATERIALS.index(mat)})
            total_tris += len(flipped) // 3
        if prims:
            node["mesh"] = len(meshes)
            meshes.append({"primitives": prims})
        nodes.append(node)

    # Eye locator at origin
    nodes.append({"name": "loc_eye", "translation": [0.0, 0.0, 0.0]})

    blob.extend(bytes(-len(blob) % 4))
    doc = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": m} for m in MATERIALS],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    out = (
        struct.pack("<3I", 0x46546C67, 2, 28 + len(text) + len(blob))
        + struct.pack("<2I", len(text), 0x4E4F534A) + text
        + struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob)
    )
    path.write_bytes(out)
    print(f"wrote {path.name}: {total_tris:,} triangles, {len(out):,} bytes ({len(parts)} parts)")
    return total_tris


def verify_2000_rays(parts):
    """Cast 2,000 golden-spiral rays from eye (0,0,0): must hit front-facing solid or glass, 0 misses, 0 backfaces."""
    v0s, v1s, v2s, mats, names = [], [], [], [], []
    for p in parts:
        piv = np.array(p.pivot, dtype=np.float32)
        for mat, (verts, _, idx) in p.lists.items():
            if not idx:
                continue
            pos = np.array([v[0] for v in verts], dtype=np.float32) + piv
            tris = np.array(idx, dtype=np.int32).reshape(-1, 3)
            v0s.append(pos[tris[:, 0]])
            v1s.append(pos[tris[:, 1]])
            v2s.append(pos[tris[:, 2]])
            mats.extend([mat] * len(tris))
            names.extend([p.name] * len(tris))

    V0, V1, V2 = np.concatenate(v0s), np.concatenate(v1s), np.concatenate(v2s)
    E1, E2 = V1 - V0, V2 - V0
    N = np.cross(E1, E2)

    M = 2000
    ga = np.pi * (3.0 - np.sqrt(5.0))
    idx_i = np.arange(M)
    y = 1.0 - 2.0 * (idx_i + 0.5) / M
    r = np.sqrt(np.maximum(0.0, 1.0 - y * y))
    dirs = np.stack([r * np.cos(ga * idx_i), y, r * np.sin(ga * idx_i)], axis=1).astype(np.float32)

    front = back = glass = misses = 0
    back_parts = {}
    miss_dirs = []
    for d in dirs:
        pvec = np.cross(d, E2)
        det = np.einsum("ij,ij->i", E1, pvec)
        valid = np.abs(det) > 1e-8
        inv_det = np.zeros_like(det)
        inv_det[valid] = 1.0 / det[valid]
        tvec = -V0
        u = np.einsum("ij,ij->i", tvec, pvec) * inv_det
        valid &= (u >= 0.0) & (u <= 1.0)
        qvec = np.cross(tvec, E1)
        v = np.einsum("j,ij->i", d, qvec) * inv_det
        valid &= (v >= 0.0) & (u + v <= 1.0)
        t = np.einsum("ij,ij->i", E2, qvec) * inv_det
        valid &= t > 0.02
        hits = np.where(valid)[0]
        if len(hits) == 0:
            misses += 1
            miss_dirs.append(d)
            continue
        best = hits[np.argmin(t[hits])]
        if mats[best] == "canopy_glass":
            glass += 1
        elif float(np.dot(N[best], d)) < 0.0:
            front += 1
        else:
            back += 1
            back_parts[names[best]] = back_parts.get(names[best], 0) + 1
    print(f"2,000-ray check: front_solid={front}, glass={glass}, backfaces={back}, misses={misses}")
    if back_parts:
        print("  backface parts:", back_parts)
    if miss_dirs:
        md = np.array(miss_dirs)
        print(f"  miss sample dirs (first 5): {md[:5].round(3).tolist()}")
    assert misses == 0, f"cockpit has {misses} open rays!"
    assert back == 0, f"cockpit has {back} backfaces: {back_parts}"


def main():
    global OUT
    if len(sys.argv) > 1:
        OUT = Path(sys.argv[1])
        OUT.mkdir(parents=True, exist_ok=True)
    build_textures()
    parts = [build_shell()]
    parts += build_panel_and_instruments()
    parts.append(build_consoles())
    parts += build_pedals_and_own_seat()
    parts += build_controls_and_hands()
    parts.append(build_copilot())
    tris = write_glb(OUT / "heron_cockpit.glb", parts)
    assert tris <= 30000, f"exceeded 30,000 TV triangle budget ({tris})"
    verify_2000_rays(parts)


if __name__ == "__main__":
    main()
