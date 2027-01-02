#!/usr/bin/env python3
"""Builds the Alaskan bush plane (PA-18-150 class), outside and in:
cub.glb, cub_cockpit.glb, cub_color.webp and cub_detail.webp.

    python3 cub.py          (needs numpy and pillow)

Body axes in metres from CG: +X right, +Y up, +Z ahead.
Cockpit vertices are stored relative to EYE = (0.0, 0.445, 0.07).
"""
import json
import math
import random
import struct
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
SIZE = 2048
EYE = (0.0, 0.445, 0.07)
SILL = 0.045
FIRE = 1.10
PANEL = 0.74
ROOF_Y = 0.585
FLOOR_Y = -0.520
WALL_X = 0.370

REACH_EXT = 7.0
REACH_IN = 2.4

# Solid material swatches in the bottom rows of the 2048x2048 atlas:
# name: (R, G, B, rough_0_255, metal_0_255, ao_0_255)
PALETTE = {
    "red":       (148,  34,  24,  72,   0, 248),
    "cream":     (216, 208, 186,  80,   0, 248),
    "black":     ( 26,  27,  29, 168,   0, 240),
    "panel":     ( 34,  36,  38, 176,  16, 236),
    "metal":     (164, 168, 170,  84, 215, 245),
    "metal_worn":(192, 194, 192,  64, 235, 250),
    "chrome":    (216, 220, 224,  44, 245, 252),
    "brass":     (186, 152,  76,  72, 225, 248),
    "tube":      ( 52,  55,  43, 182,   6, 238),  # dull dark olive: one looks past it, as in the real one
    "tube_dark": ( 34,  36,  29, 196,   4, 216),
    "rubber":    ( 28,  29,  31, 224,   0, 230),
    "tyre":      ( 26,  26,  28, 228,   0, 232),
    "seat":      ( 86,  72,  54, 226,   0, 236),
    "leather":   ( 54,  40,  30, 156,   0, 238),
    "leather_dk":( 32,  29,  27, 168,   0, 234),
    "floor":     ( 74,  68,  56, 206,   0, 234),
    "lining":    (184, 176, 154, 218,   0, 242),
    "engine":    ( 64,  66,  68, 136, 160, 235),
    "white":     (228, 226, 218, 126,   0, 250),
    "needle":    (242, 238, 224, 144,   0, 255),
    "skin":      (172, 124,  94, 204,   0, 245),
    "jacket":    ( 62,  74,  58, 228,   0, 238),
    "trouser":   ( 52,  58,  68, 232,   0, 236),
    "glove":     (128,  94,  62, 172,   0, 240),
    "glove_palm":( 92,  66,  44, 196,   0, 232),
    "boot":      ( 64,  44,  30, 176,   0, 232),
    "cap":       ( 42,  50,  68, 228,   0, 240),
    "blade":     ( 36,  38,  40, 112,  40, 244),
    "tip":       (212, 166,  42, 112,   0, 248),
    "headset":   ( 46,  58,  48, 130,  20, 240),
    "knob":      (168,  34,  26,  86,   0, 246),
    "webbing":   ( 54,  56,  50, 236,   0, 232),
    "wood":      (134,  88,  46,  92,   0, 244),
    "bungee_r":  (154,  38,  32, 214,   0, 240),
    "bungee_g":  ( 66,  84,  54, 214,   0, 240),
    "thermos_r": (152,  32,  26,  56,  32, 248),
    "lamp":      (236, 184,  92,  96,   0, 255),
    "cowl_in":   ( 44,  48,  46, 164,  24, 232),
    "tarp":      ( 76,  88,  66, 230,   0, 236),
    "dust_edge": (160, 152, 138, 210,   0, 240),
}
NAMES = list(PALETTE)
CELL = 64

# 2048x2048 Atlas regions: (x, y, w, h)
DIAL_NAMES = ["speed", "height", "rpm", "climb", "oil", "slip", "fuel", "compass"]
DIALS = {name: (i * 256 + 4, 4, 248, 248) for i, name in enumerate(DIAL_NAMES)}
TOP = (0, 260, 1024, 252)
UNDER = (0, 516, 1024, 252)
SIDE = (1024, 260, 1024, 508)

TEX_CRACKLE = (0, 776, 512, 256)
TEX_WOOD = (512, 776, 512, 256)
TEX_CLOTH = (1024, 776, 512, 256)
TEX_LEATHER = (1536, 776, 512, 256)

TEX_MAP = (0, 1040, 384, 384)
TEX_RADIO = (384, 1040, 384, 192)
TEX_TROUSER = (384, 1232, 384, 192)
TEX_FLOOR = (768, 1040, 384, 384)
TEX_CANVAS = (1152, 1040, 384, 384)
TEX_JACKET = (1536, 1040, 256, 384)
TEX_THERMOS = (1792, 1040, 256, 384)
TEX_DATAPLATE = (0, 1432, 512, 128)
TEX_QUADPLATE = (512, 1432, 512, 128)
TEX_TRIMPLATE = (1024, 1432, 512, 128)
TEX_COMPCARD = (1536, 1432, 512, 128)
TEX_PLACARD = (0, 1568, 1024, 96)
TEX_KNOBPLATE = (1024, 1568, 512, 96)


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def scale(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def lerp3(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    n = math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]) or 1.0
    return (a[0] / n, a[1] / n, a[2] / n)


def cell(name):
    i = NAMES.index(name or "cream")
    col, row = i % 32, i // 32
    return ((col + 0.5) * CELL / SIZE, (SIZE - CELL * (1.5 + row)) / SIZE)


def within(area, u, v):
    x, y, w, h = area
    u = max(0.0, min(1.0, u))
    v = max(0.0, min(1.0, v))
    return ((x + 2 + u * (w - 4)) / SIZE, (y + 2 + v * (h - 4)) / SIZE)


class Part:
    """One moving or fixed piece, coordinates stored relative to `at`."""

    def __init__(self, name, at=(0, 0, 0), axis=None, limits=(0, 0)):
        self.name, self.at, self.axis, self.limits = name, at, axis, limits
        self.lists = {}

    def corner(self, p, n, uv, material):
        points, known, order = self.lists.setdefault(material, ([], {}, []))
        n = unit(n)
        key = (round(p[0], 5), round(p[1], 5), round(p[2], 5), round(n[0], 3), round(n[1], 3), round(n[2], 3), round(uv[0], 5), round(uv[1], 5))
        if key not in known:
            known[key] = len(points)
            points.append((sub(p, self.at), n, uv))
        return known[key]

    def triangle(self, corners, material="plain"):
        a, b, c = corners[0][0], corners[1][0], corners[2][0]
        n = cross(sub(b, a), sub(c, a))
        if dot(n, n) < 1e-14:
            return
        avg_n = (corners[0][1][0] + corners[1][1][0] + corners[2][1][0],
                 corners[0][1][1] + corners[1][1][1] + corners[2][1][1],
                 corners[0][1][2] + corners[1][1][2] + corners[2][1][2])
        faces = dot(n, avg_n)
        ids = [self.corner(*x, material) for x in corners]
        self.lists[material][2].extend(ids if faces >= 0 else (ids[0], ids[2], ids[1]))

    def quad(self, points, paint, toward, material="plain", uvs=None, both=False):
        n = unit(cross(sub(points[1], points[0]), sub(points[-1], points[0])))
        if dot(n, toward) < 0:
            n = (-n[0], -n[1], -n[2])
        for way in (n, (-n[0], -n[1], -n[2])) if both else (n,):
            c = [(p, way, uvs[i] if uvs else cell(paint)) for i, p in enumerate(points)]
            for k in range(1, len(c) - 1):
                self.triangle((c[0], c[k], c[k + 1]), material)

    def disc(self, centre, normal, r, paint, sides=16, material="plain", uv_fn=None):
        n = unit(normal)
        ref = (0, 1, 0) if abs(n[1]) < 0.9 else (1, 0, 0)
        u = unit(cross(ref, n))
        v = cross(n, u)
        pts = [add(centre, add(scale(u, r * math.cos(k / sides * math.tau)), scale(v, r * math.sin(k / sides * math.tau)))) for k in range(sides)]
        uvs = [uv_fn(k, sides) for k in range(sides)] if uv_fn else None
        self.quad(pts, paint, n, material=material, uvs=uvs)

    def tube(self, a, b, r, paint, sides=10, flat=1.0, r2=None, caps=True, uv_area=None):
        d = unit(sub(b, a))
        s = unit(cross(d, (0, 0, 1) if abs(d[2]) < 0.9 else (0, 1, 0)))
        t = cross(d, s)
        ends = []
        r2 = r if r2 is None else r2
        for end_i, (p, k) in enumerate(((a, r), (b, r2))):
            ring_pts = []
            for i in range(sides):
                w = i / sides * math.tau
                cx, cy = math.cos(w), math.sin(w)
                n = tuple(cx * s[j] + cy * t[j] / flat for j in range(3))
                pos = tuple(p[j] + k * (cx * s[j] * flat + cy * t[j]) for j in range(3))
                uv = within(uv_area, i / sides, float(end_i)) if uv_area else cell(paint)
                ring_pts.append((pos, n, uv))
            ends.append(ring_pts)
        for i in range(sides):
            j = (i + 1) % sides
            self.triangle((ends[0][i], ends[0][j], ends[1][j]))
            self.triangle((ends[0][i], ends[1][j], ends[1][i]))
        if caps:
            self.quad([x[0] for x in ends[0]], paint, scale(d, -1))
            self.quad([x[0] for x in ends[1]], paint, d)

    def loft(self, rings, paint, uv=None, inside=False, keep=lambda i, k: True, material="plain"):
        n = len(rings[0])
        def normal(i, k):
            along = sub(rings[min(i + 1, len(rings) - 1)][k], rings[max(i - 1, 0)][k])
            around = sub(rings[i][(k + 1) % n], rings[i][k - 1])
            v = cross(along, around)
            middle = tuple(sum(p[j] for p in rings[i]) / n for j in range(3))
            out = sub(rings[i][k], middle)
            sgn = 1 if dot(v, out) >= 0 else -1
            return tuple(x * sgn * (-1 if inside else 1) for x in v)
        for i in range(len(rings) - 1):
            for k in range(n):
                if not keep(i, k):
                    continue
                name = paint(i, k) if callable(paint) else paint
                put = lambda a, b: (rings[a][b % n], normal(a, b % n), uv(a, b) if uv else cell(name))
                self.triangle((put(i, k), put(i, k + 1), put(i + 1, k + 1)), material)
                self.triangle((put(i, k), put(i + 1, k + 1), put(i + 1, k)), material)

    def strip_grid(self, rows, paint, toward_fn, uv_fn=None, material="plain", smooth=True):
        """Open grid of (R x C) points. Normal oriented by toward_fn(p)."""
        R, C = len(rows), len(rows[0])
        if smooth:
            norms = [[None] * C for _ in range(R)]
            for i in range(R):
                for j in range(C):
                    du = sub(rows[min(i + 1, R - 1)][j], rows[max(i - 1, 0)][j])
                    dv = sub(rows[i][min(j + 1, C - 1)], rows[i][max(j - 1, 0)])
                    n = unit(cross(du, dv))
                    tw = toward_fn(rows[i][j]) if callable(toward_fn) else toward_fn
                    if dot(n, tw) < 0:
                        n = scale(n, -1)
                    norms[i][j] = n
            for i in range(R - 1):
                for j in range(C - 1):
                    p00, p10, p11, p01 = rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1]
                    n00, n10, n11, n01 = norms[i][j], norms[i + 1][j], norms[i + 1][j + 1], norms[i][j + 1]
                    uv00 = uv_fn(i, j) if uv_fn else cell(paint)
                    uv10 = uv_fn(i + 1, j) if uv_fn else cell(paint)
                    uv11 = uv_fn(i + 1, j + 1) if uv_fn else cell(paint)
                    uv01 = uv_fn(i, j + 1) if uv_fn else cell(paint)
                    self.triangle(((p00, n00, uv00), (p10, n10, uv10), (p11, n11, uv11)), material)
                    self.triangle(((p00, n00, uv00), (p11, n11, uv11), (p01, n01, uv01)), material)
        else:
            for i in range(R - 1):
                for j in range(C - 1):
                    pts = [rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1]]
                    mid = scale(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25)
                    tw = toward_fn(mid) if callable(toward_fn) else toward_fn
                    uvs = [uv_fn(i, j), uv_fn(i + 1, j), uv_fn(i + 1, j + 1), uv_fn(i, j + 1)] if uv_fn else None
                    self.quad(pts, paint, tw, material=material, uvs=uvs)

    def lid(self, ring_pts, paint, toward):
        self.quad(ring_pts, paint, toward)

    def box(self, low, high, paint, tilt=0.0, uv_area=None):
        x, y, z = zip(low, high)
        at = lambda i, j, k: (x[i], y[j] + tilt * (z[k] - z[0]), z[k])
        uvq = [within(uv_area, 0, 0), within(uv_area, 0, 1), within(uv_area, 1, 1), within(uv_area, 1, 0)] if uv_area else None
        for f, way in (
            (((0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)), (-1, 0, 0)),
            (((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)), (1, 0, 0)),
            (((0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)), (0, -1, 0)),
            (((0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)), (0, 1, 0)),
            (((0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)), (0, 0, -1)),
            (((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), (0, 0, 1)),
        ):
            self.quad([at(*c) for c in f], paint, way, uvs=uvq)

    def screw(self, p, toward, r=0.0045, depth=0.0022):
        """A countersunk stainless screw with dark recess slot."""
        tw = unit(toward)
        self.tube(p, add(p, scale(tw, depth)), r, "metal_worn", sides=8, caps=True)
        self.disc(add(p, scale(tw, depth + 0.0004)), tw, r * 0.45, "black", sides=6)

    def sweep_path(self, pts, radii, paint, sides=10, caps=True, uv_area=None):
        """Smoothly sweeps circular cross-sections along a 3D polyline."""
        n_pts = len(pts)
        rings = []
        prev_u = None
        for i, (p, r) in enumerate(zip(pts, radii)):
            if i == 0:
                d = unit(sub(pts[1], pts[0]))
            elif i == n_pts - 1:
                d = unit(sub(pts[-1], pts[-2]))
            else:
                d = unit(sub(pts[i + 1], pts[i - 1]))
            if prev_u is None:
                ref = (0, 0, 1) if abs(d[2]) < 0.9 else (0, 1, 0)
                u = unit(cross(d, ref))
            else:
                u = unit(sub(prev_u, scale(d, dot(prev_u, d))))
            prev_u = u
            v = cross(d, u)
            rings.append([add(p, add(scale(u, r * math.cos(k / sides * math.tau)), scale(v, r * math.sin(k / sides * math.tau)))) for k in range(sides)])
        uv_fn = (lambda i, k: within(uv_area, (k % sides) / sides, i / max(1, n_pts - 1))) if uv_area else None
        self.loft(rings, paint, uv=uv_fn)
        if caps:
            self.lid(rings[0], paint, scale(unit(sub(pts[1], pts[0])), -1))
            self.lid(rings[-1], paint, unit(sub(pts[-1], pts[-2])))


def ring(z, half, low, high, sides=16, square=2.6):
    out = []
    for k in range(sides):
        a = k / sides * math.tau
        s, c = math.sin(a), math.cos(a)
        e = 2 / square
        x, y = math.copysign(abs(s) ** e, s), math.copysign(abs(c) ** e, c)
        out.append((half * x, (low + high) / 2 + (high - low) / 2 * y, z))
    return out


# =============================================================================
# EXTERIOR (cub.glb) — matches simulation anchors, adds boot cowl & skylight hole
# =============================================================================

NOSE = [(1.86, .20, -.20, .20), (1.80, .33, -.30, .27), (1.60, .37, -.40, .31), (1.35, .38, -.48, .33), (FIRE, .385, -.54, .35)]
CABIN = [(FIRE, .385, -.54, SILL), (.44, .395, -.61, SILL), (-.49, .395, -.61, SILL), (-1.45, .37, -.52, SILL)]
BACK = [(-1.45, .37, -.52, .60), (-2.1, .30, -.42, .44), (-3.0, .20, -.28, .31), (-3.9, .11, -.13, .22), (-4.5, .045, -.02, .16)]

AIRFOIL = [(0, .030), (.02, .066), (.08, .098), (.2, .122), (.35, .124), (.55, .102), (.74, .066), (.74, .004), (.35, .0), (.08, .004), (.02, .014)]
CHORD, LEAD, LOW = 1.60, .45, .585


def lean(x):
    return .017 * abs(x)


def side_uv(rings):
    def at(i, k):
        p = rings[i][k % len(rings[i])]
        return within(SIDE, (2.0 - p[2]) / 7.0, min(max((.75 - p[1]) / 1.4, 0), 1))
    return at


def wing_uv(x, share, upper):
    u = abs(x) / 5.4
    return within(TOP if upper else UNDER, u, share)


def fuselage(s, near):
    sides = 16 if near else 8
    for shape in (NOSE, CABIN, BACK):
        rings = [ring(*r[:2], *r[2:], sides=sides) for r in (shape if near else shape[::2] + shape[-1:])]
        s.loft(rings, "red", uv=side_uv(rings), keep=lambda i, k: shape is not CABIN or not (k in (0, 1, 14, 15) or i == 1 and 2 <= k < 6))
    front = ring(1.86, .20, -.20, .20, sides=sides)
    s.lid(front, "black", (0, 0, 1))
    # Exterior boot cowl tucked cleanly inside the rounded nose cross-section (zero slivers above interior cowl)
    for side in (-1, 1):
        cowl_pts = [
            (side * 0.372, SILL, 1.09), (side * 0.386, SILL, 0.45),
            (side * 0.380, 0.13, 0.45), (side * 0.352, 0.185, 0.76), (side * 0.295, 0.255, 1.08),
        ]
        s.quad(cowl_pts, "red", (side, 0, 0), uvs=[within(SIDE, (2.0 - p[2]) / 7.0, min(max((.75 - p[1]) / 1.4, 0), 1)) for p in cowl_pts])
    # Top boot-cowl deck curving gently over the firewall inside the nose contour
    s.quad([(-0.295, 0.255, 1.08), (0.0, 0.325, 1.08), (0.0, 0.265, 0.74), (-0.352, 0.185, 0.76)], "red", (-0.2, 1, 0))
    s.quad([(0.0, 0.325, 1.08), (0.295, 0.255, 1.08), (0.352, 0.185, 0.76), (0.0, 0.265, 0.74)], "red", (0.2, 1, 0))
    if not near:
        return
    for side in (-1, 1):
        s.box((side * .19 - .10, -.06, 1.80), (side * .19 + .10, .10, 1.868), "black")
        for z in (1.62, 1.30):
            s.box((min(side * .30, side * .47), -.04, z - .12), (max(side * .30, side * .47), .13, z + .10), "engine")
        s.tube((side * .22, -.42, 1.45), (side * .20, -.66, 1.22), .035, "metal", 8)


def ext_walls(s):
    rings = [[(.96 * x, y + (.02 if y < -.3 else 0), z) for x, y, z in ring(*r)] for r in CABIN]
    s.loft(rings, lambda i, k: "floor" if 5 <= k < 11 else "lining", inside=True, keep=lambda i, k: 2 <= k < 14 and not (i == 1 and k < 6))


def ext_canopy(near):
    """Exterior cabin glazing, skylight glass, and exterior cabin tubes.
    Named 'canopy' so Show::FROM_INSIDE hides it while sitting inside cub_cockpit.glb."""
    c = Part("canopy")
    top = .60
    for side in (-1, 1):
        way = (side, 0, 0)
        x = side * .388
        c.quad([(x, .25, .98), (x, .58, .47), (x, .16, .47), (x, .24, 1.02)], "", way, "canopy_glass")
        if side < 0:
            c.quad([(x, SILL, .45), (x, top, .45), (x, top, -.50), (x, SILL, -.50)], "", way, "canopy_glass")
        c.quad([(x, SILL, -.52), (x, top, -.52), (x, top, -.98), (x * .95, SILL + .1, -1.42), (x * .95, SILL, -1.44)], "", way, "canopy_glass")
        r = .014
        for a, b in [((x, .22, 1.05), (x, .60, .46)), ((x, SILL, .46), (x, .60, .46)), ((x, SILL, -.51), (x, .60, -.51)), ((x, SILL, -1.44), (x, .60, -.98)), ((x, SILL, 1.08), (x, SILL, -1.44))]:
            c.tube(a, b, r, "tube", 6 if near else 3)
    for side in (-1, 1):
        c.tube((side * .05, .335, 1.06), (side * .30, .60, .46), .012, "tube", 6 if near else 3)
    c.quad([(-.30, .33, 1.06), (.30, .33, 1.06), (.36, .60, .46), (-.36, .60, .46)], "", (0, 1, 1), "canopy_glass")
    for side in (-1, 1):
        c.quad([(side * .30, .33, 1.06), (side * .388, .22, 1.02), (side * .388, .58, .47), (side * .36, .60, .46)], "", (side, .6, .4), "canopy_glass")
    # Skylight exterior pane & exterior leading-edge fairing (hidden when sitting inside cub_cockpit.glb)
    c.quad([(-.32, LOW + .09, .41), (.32, LOW + .09, .41), (.32, LOW + .11, -.12), (-.32, LOW + .11, -.12)], "", (0, 1, 0), "canopy_glass")
    c.box((-.36, LOW + .02, .42), (.36, LOW + .11, .455), "red")
    return c


def wing(s, near, middle=True):
    foil = AIRFOIL if near else AIRFOIL[::2] + AIRFOIL[-1:]
    for side in (-1, 1):
        def section(x, chord=1.0, thick=1.0, back=0.0):
            return [(side * x, LOW + lean(x) + h * CHORD * thick + .02 * (1 - thick), LEAD - back - c * CHORD * chord) for c, h in foil]
        ends = [section(.42), section(2.7), section(4.95), section(5.22, .985, .75, .03), section(5.36, .90, .42, .13), section(5.40, .74, .10, .26)]
        n = len(foil)
        uppers = sum(1 for c, h in foil[:foil.index(max(foil, key=lambda p: p[0]))]) + 1
        def uv(i, k):
            c = foil[k % n][0]
            return wing_uv(ends[i][0][0], c, k % n < uppers or k == n)
        s.loft(ends, "cream", uv=uv, keep=lambda i, k: True)
        s.lid(ends[-1], "red", (side, 0, 0))
    if middle:
        # Leave the forward skylight area (z in -0.14..0.43, |x| < 0.34) open so sky shines right through!
        for side in (-1, 1):
            strip = [[(side * x, LOW + h * CHORD, LEAD - c * CHORD) for c, h in foil] for x in (.42, .34)]
            s.loft(strip[::side], "cream")
        # Solid aft centre-section behind the skylight (c >= 0.36, i.e., z <= -0.13)
        aft_foil = [(c, h) for c, h in foil if c >= 0.35]
        aft_roof = [[(x, LOW + h * CHORD, LEAD - c * CHORD) for c, h in aft_foil] for x in (.34, -.34)]
        s.loft(aft_roof, "cream")


def hinged(names, near, part, spans):
    out = []
    for side, tag in ((-1, "_l"), (1, "_r")):
        a, b = spans
        hinge = lambda x: (side * x, LOW + lean(x) + .035 * CHORD, LEAD - .745 * CHORD)
        p = Part(part + tag, hinge(a), (1, 0, 0), names)
        rows = []
        for x in (a, b):
            y, z = LOW + lean(x), LEAD
            rows.append([(side * x, y + h * CHORD, z - c * CHORD) for c, h in ((.75, .064), (.88, .034), (1.0, .008), (1.0, .0), (.75, .004))])
        p.loft(rows, "cream", uv=lambda i, k: wing_uv(rows[i][0][0], (.75, .88, 1, 1, .75)[k % 5], k % 5 < 3))
        for row, way in ((rows[0], -side), (rows[1], side)):
            p.lid(row, "cream", (way, 0, 0))
        out.append(p)
    return out


def struts(s, near):
    n = 6 if near else 3
    for side in (-1, 1):
        foot = (side * .385, -.54, .36)
        for z in (.14, -.70):
            s.tube(foot, (side * 2.62, LOW + lean(2.6) + .01, z), .034, "cream", n, .42)
        if near:
            for z in (.14, -.70):
                a = [foot[i] + ((side * 2.62, LOW + .05, z)[i] - foot[i]) * .55 for i in range(3)]
                s.tube(a, (side * 1.6, LOW + .03, z), .012, "cream", 4)


def undercarriage(s, near):
    n = 6 if near else 3
    for side in (-1, 1):
        axle = (side * .86, -.955, .36)
        for z in (.86, .02):
            s.tube((side * .36, -.55, z), axle, .024, "red", n, .7)
        s.quad([(side * .36, -.55, .86), (side * .36, -.55, .02), axle], "red", (side, 1, 0), both=True)
        s.tube((0, -.72, .40), axle, .02, "black", n)
    s.tube((0, -.02, -4.30), (0, -.10, -4.78), .016, "black", 4)


def wheels(near):
    out = []
    for side, tag in ((-1, "_l"), (1, "_r")):
        at = (side * .98, -.965, .36)
        p = Part("wheel_main" + tag, at)
        tyre(p, at, .395, .165, 18 if near else 8)
        for w in (-1, 1):
            hub = [(at[0] + w * .10, at[1] + .24 * math.cos(k / 8 * math.tau), at[2] + .24 * math.sin(k / 8 * math.tau)) for k in range(8)]
            p.lid(hub, "metal", (w, 0, 0))
        out.append(p)
    at = (0, -.17, -4.80)
    p = Part("wheel_tail", at)
    tyre(p, at, .10, .035, 10 if near else 6)
    p.lid([(.03, at[1] + .07 * math.cos(k / 6 * math.tau), at[2] + .07 * math.sin(k / 6 * math.tau)) for k in range(6)], "metal", (1, 0, 0))
    out.append(p)
    return out


def tyre(p, at, r, half, n):
    shape = [(-.60, .60), (-.95, .78), (-.80, .95), (-.35, 1.0), (.35, 1.0), (.80, .95), (.95, .78), (.60, .60)] if n > 8 else [(-.8, .55), (-.8, .95), (.8, .95), (.8, .55)]
    for i in range(len(shape) - 1):
        for k in range(n):
            def put(j, m):
                a = m / n * math.tau
                w, d = shape[j]
                b, c = shape[max(j - 1, 0)], shape[min(j + 1, len(shape) - 1)]
                nx, nr = (b[1] - c[1]) * r, (c[0] - b[0]) * half
                return ((at[0] + w * half, at[1] + d * r * math.cos(a), at[2] + d * r * math.sin(a)), (nx, nr * math.cos(a), nr * math.sin(a)), cell("tyre"))
            p.triangle((put(i, k), put(i, k + 1), put(i + 1, k + 1)), "tyre")
            p.triangle((put(i, k), put(i + 1, k + 1), put(i + 1, k)), "tyre")


def plate(p, outline, thick, flat, paint):
    n = len(outline)
    middle = [sum(q[j] for q in outline) / n for j in range(3)]
    for way in (-1, 1):
        off = [0, 0, 0]
        off[flat] = way * thick / 2
        inner = [tuple(q[j] + (middle[j] - q[j]) * .07 + off[j] for j in range(3)) for q in outline]
        p.quad(inner, paint, tuple(way if j == flat else 0 for j in range(3)))
        for k in range(n):
            a, b, c, d = outline[k], outline[(k + 1) % n], inner[(k + 1) % n], inner[k]
            p.quad([a, b, c, d], paint, tuple((x + y) / 2 - m + (way * .4 if j == flat else 0) for j, (x, y, m) in enumerate(zip(a, b, middle))))


def tail(s, near):
    y = .13
    tips = [(.06, -3.62), (.55, -3.70), (1.10, -3.90), (1.38, -4.08), (1.42, -4.20), (.06, -4.20)]
    moves = [(.10, -4.22), (1.42, -4.22), (1.46, -4.36), (1.38, -4.55), (1.10, -4.66), (.40, -4.66), (.16, -4.52)]
    out = []
    for side, tag in ((-1, "_l"), (1, "_r")):
        plate(s, [(side * x, y, z) for x, z in tips], .035, 1, "cream")
        p = Part("stab" + tag, (side * .1, y, -4.21), (1, 0, 0), (-26, 16))
        plate(p, [(side * x, y, z) for x, z in moves], .03, 1, "cream")
        out.append(p)
    plate(s, [(0, .13, -3.55), (0, .42, -3.80), (0, .80, -4.12), (0, .98, -4.27), (0, .98, -4.36), (0, .10, -4.44)], .04, 0, "red")
    p = Part("rudder_l", (0, .3, -4.40), (0, 1, 0), (-25, 25))
    plate(p, [(0, 1.02, -4.38), (0, 1.00, -4.62), (0, .86, -4.80), (0, .60, -4.90), (0, .25, -4.90), (0, .02, -4.76), (0, -.02, -4.50), (0, .05, -4.44)], .035, 0, "red")
    out.append(p)
    if near:
        for side in (-1, 1):
            s.tube((0, .80, -4.15), (side * .98, y, -4.15), .004, "metal", 3)
            s.tube((0, -.02, -4.15), (side * .98, y, -4.15), .004, "metal", 3)
    return out


def propeller(near):
    at = (0, .02, 1.95)
    p = Part("propeller", at)
    for side in (-1, 1):
        rows = []
        for r, chord, twist in ((.06, .05, 60), (.30, .075, 42), (.62, .068, 26), (.86, .05, 19), (.94, .02, 18)):
            a = math.radians(twist)
            c, s = math.cos(a) * side, math.sin(a)
            rows.append([(at[0] + side * k * chord * c + t * s * .3, at[1] + side * r, at[2] + k * chord * s + t * math.cos(a)) for k, t in ((-1, 0), (0, .010), (1, 0), (0, -.010))])
        p.loft(rows, lambda i, k: "tip" if i == 3 else "blade")
    p.tube((0, .02, 1.86), (0, .02, 2.02), .065, "metal", 10, r2=.045)
    p.lid([(.045 * math.cos(k / 8 * math.tau), .02 + .045 * math.sin(k / 8 * math.tau), 2.02) for k in range(8)], "metal", (0, 0, 1))
    return p


def ext_door():
    x = .392
    up = Part("hatch_up", (x, .60, 0))
    up.quad([(x, SILL + .01, .44), (x, .59, .44), (x, .59, -.49), (x, SILL + .01, -.49)], "", (1, 0, 0), "canopy_glass")
    for a, b in [((x, SILL, .44), (x, .59, .44)), ((x, SILL, -.49), (x, .59, -.49)), ((x, SILL + .01, .44), (x, SILL + .01, -.49)), ((x, .59, .44), (x, .59, -.49))]:
        up.tube(a, b, .012, "tube", 6)
    down = Part("hatch_down", (x, -.52, 0))
    face = [(x + .008, SILL, .44), (x + .008, SILL, -.49), (x + .008, -.52, -.44), (x + .008, -.52, .40)]
    down.quad(face, "red", (1, 0, 0), uvs=[within(SIDE, (2.0 - z) / 7.0, (.75 - y) / 1.4) for _, y, z in face])
    down.quad([(x - .008, y, z) for _, y, z in face], "lining", (-1, 0, 0))
    return [up, down]


def ext_pilot():
    p = Part("pilot")
    for z, coat, cap in ((-.12, "jacket", "cap"), (-.98, "seat", "red")):
        body = [ring(0, .13, 0, .18, 8, 2.2), ring(0, .21, 0, .22, 8, 2.2), ring(0, .22, 0, .20, 8, 2.2), ring(0, .09, 0, .12, 8, 2.0)]
        p.loft([[(x, y0, z - .09 + y) for x, y, _ in r] for r, y0 in zip(body, (-.35, -.05, .12, .20))], coat)
        head = [(.20, .05), (.25, .075), (.34, .095), (.42, .090), (.47, .055), (.49, .01)]
        p.loft([[(r * math.sin(k / 8 * math.tau), y, z + .01 + 1.12 * r * math.cos(k / 8 * math.tau)) for k in range(8)] for y, r in head], lambda i, k: cap if i > 2 else "skin")
        for side in (-1, 1):
            p.box((side * .10 - .02, .30, z - .03), (side * .10 + .02, .38, z + .05), "headset")
    return p


def exterior():
    near = True
    s = Part("body")
    fuselage(s, near)
    wing(s, near)
    struts(s, near)
    undercarriage(s, near)
    parts = [s, ext_canopy(near)] + tail(s, near) + hinged((-10, 50), near, "flaperon", (.45, 2.68)) + hinged((-18, 18), near, "aileron", (2.74, 4.95)) + wheels(near) + [propeller(near)]
    parts += ext_door()
    tub = Part("cockpit_tub")
    ext_walls(tub)
    parts += [tub, ext_pilot()]
    return parts


# =============================================================================
# COCKPIT (cub_cockpit.glb) — solid, closed all round, authentic bush plane
# =============================================================================

# Boot cowl upper curve from z = 0.45 (front door post) to z = 1.07 (windscreen foot)
# Profile at z=1.07 across x in [-0.37..0.37]: crest y=0.330 at x=0, curving to y=0.220 at x=±0.37
def cowl_y(x, z):
    """Height of the sloped top cowl / boot-cowl shoulder."""
    t = max(0.0, min(1.0, (z - 0.45) / (1.07 - 0.45)))
    u = abs(x) / WALL_X
    # At z=1.07: crest 0.332 at x=0, dipping smoothly to 0.215 at x=±0.37
    front_y = 0.332 - 0.117 * (u ** 1.8)
    # At z=0.74 (panel top): crest 0.295 at x=0, dipping to 0.175 at x=±0.37
    panel_y = 0.295 - 0.120 * (u ** 1.7)
    # At z=0.45 (door post): side sill meets 0.055 at x=±0.37
    if z >= PANEL:
        s = (z - PANEL) / (1.07 - PANEL)
        return panel_y + (front_y - panel_y) * s
    else:
        s = (z - 0.45) / (PANEL - 0.45)
        return SILL + (panel_y - SILL) * s


def add_frame_channel(s, a, b, normal_in, side_out, width=0.024, depth=0.018, paint="tube", screws=0):
    """Multi-section canopy/window channel: rubber glazing lip, painted or metal rail,
    bevelled edge (bright only on bare metal), and optional row of countersunk stainless screws."""
    d = unit(sub(b, a))
    ni = unit(normal_in)
    so = unit(side_out)
    edge = "tube_dark" if paint == "tube" else "metal_worn"
    # Ensure orthogonal frame
    so = unit(sub(so, scale(d, dot(so, d))))
    ni = unit(sub(ni, scale(d, dot(ni, d))))
    ni = unit(sub(ni, scale(so, dot(ni, so))))
    # Cross-section: rubber lip toward glass (-so), raised metal/painted body, bevelled outer trim
    prof = [
        (-width * 0.55, -depth * 0.25, "rubber"),
        (-width * 0.45,  depth * 0.30, "rubber"),
        (-width * 0.32,  depth * 0.55, edge),
        (-width * 0.24,  depth * 0.65, paint),
        ( width * 0.28,  depth * 0.65, paint),
        ( width * 0.38,  depth * 0.52, edge),
        ( width * 0.48,  depth * 0.18, "rubber"),
        ( width * 0.52, -depth * 0.30, "rubber"),
    ]
    for k in range(len(prof) - 1):
        u0, v0, col = prof[k]
        u1, v1, _ = prof[k + 1]
        p0 = add(a, add(scale(so, u0), scale(ni, v0)))
        p1 = add(a, add(scale(so, u1), scale(ni, v1)))
        q1 = add(b, add(scale(so, u1), scale(ni, v1)))
        q0 = add(b, add(scale(so, u0), scale(ni, v0)))
        # Outward face normal from channel toward cabin eye
        seg = sub(p1, p0)
        fn = unit(cross(d, seg))
        if dot(fn, ni) < -0.25 and abs(u1 - u0) > abs(v1 - v0):
            fn = scale(fn, -1)
        elif k == 0 and dot(fn, so) > 0:
            fn = scale(fn, -1)
        elif k == len(prof) - 2 and dot(fn, so) < 0:
            fn = scale(fn, -1)
        elif k in (1, 2, 3, 4, 5) and dot(fn, ni) < 0:
            fn = scale(fn, -1)
        s.quad([p0, p1, q1, q0], col, fn)
    if screws > 0:
        for i in range(screws):
            t = (i + 0.5) / screws
            pt = lerp3(a, b, t)
            sp = add(pt, add(scale(so, width * 0.02), scale(ni, depth * 0.65)))
            s.screw(sp, ni, r=0.0030, depth=0.0014)


def build_shell(s):
    """Completely closed cabin interior shell from firewall (z=1.10) to rear bulkhead (z=-1.45).
    Zero leaks in any direction (all windows closed with inward-facing canopy_glass)."""
    wx = WALL_X
    fl = FLOOR_Y
    sl = SILL
    rf = ROOF_Y
    z_fire = 1.09
    z_front = 0.455
    z_mid = -0.505
    z_rear_win = -1.38
    z_back = -1.45

    # 1. FLOORBOARD & FOOTWELL (completely sealed from z_back to z_fire)
    fl_uv = lambda x, z: within(TEX_FLOOR, (x + wx) / (2 * wx), (z_fire - z) / (z_fire - z_back))
    floor_z = [z_back, -0.95, z_mid, 0.0, z_front, PANEL, z_fire]
    floor_rows = [[(x, fl, z) for x in (-wx - 0.015, -0.22, 0.0, 0.22, wx + 0.015)] for z in floor_z]
    s.strip_grid(floor_rows, "floor", (0, 1, 0), uv_fn=lambda i, j: fl_uv(floor_rows[i][j][0], floor_rows[i][j][2]), smooth=False)

    # Raised longitudinal floor stringers & worn brushed-aluminium heel scuff plates
    for x in (-0.28, -0.05, 0.05, 0.28):
        s.box((x - 0.010, fl, z_back + 0.04), (x + 0.010, fl + 0.014, z_fire - 0.02), "tube_dark")
    for side in (-1, 1):
        s.box((side * 0.14 - 0.065, fl + 0.001, 0.48), (side * 0.14 + 0.065, fl + 0.005, 0.94), "metal_worn")
        # Floor rivet rows
        for zr in (0.52, 0.66, 0.80, 0.92):
            s.screw((side * 0.14 - 0.052, fl + 0.005, zr), (0, 1, 0), 0.0032, 0.0014)
            s.screw((side * 0.14 + 0.052, fl + 0.005, zr), (0, 1, 0), 0.0032, 0.0014)

    # 2. FIREWALL (z = 1.09, sealed floor to top cowl deck)
    fw_x = [-wx - 0.015, -0.28, -0.14, 0.0, 0.14, 0.28, wx + 0.015]
    fw_rows = []
    for fy in (0.0, 0.35, 0.70, 1.0):
        row = []
        for x in fw_x:
            top_y = cowl_y(max(-wx, min(wx, x)), 1.07) + 0.025
            row.append((x, fl - 0.01 + (top_y - (fl - 0.01)) * fy, z_fire))
        fw_rows.append(row)
    s.strip_grid(fw_rows, "cowl_in", (0, 0, -1),
                 uv_fn=lambda i, j: within(TEX_FLOOR, (fw_rows[i][j][0] + wx) / (2 * wx), i / 3.0), smooth=False)
    # Firewall stiffener ribs & cabin heater box
    for y in (-0.36, -0.18, 0.02):
        s.box((-wx + 0.02, y - 0.008, z_fire - 0.018), (wx - 0.02, y + 0.008, z_fire), "metal")
    s.box((-0.09, -0.44, z_fire - 0.075), (0.09, -0.26, z_fire), "panel")
    s.box((-0.07, -0.41, z_fire - 0.082), (0.07, -0.35, z_fire - 0.072), "black")

    # 3. LOWER CABIN WALLS (laced cloth lining) + BOOT COWL SIDES (forward of door post)
    # Left side: continuous solid lower wall z_back..z_fire (y = fl..sl)
    # Right side: solid rear lower wall z_back..z_mid, solid front boot-cowl z_front..z_fire.
    #             Door lower bay (z_mid..z_front) is closed by animated `hatch_down` + door jamb seal!
    cloth_uv = lambda z, y: within(TEX_CLOTH, (z_fire - z) / 1.3 % 1.0, max(0.0, min(1.0, (y - fl) / (sl - fl))))

    # Left lower wall (continuous)
    left_zs = [z_back, -0.98, z_mid, -0.02, z_front, PANEL, z_fire]
    left_ys = [fl - 0.01, -0.34, -0.14, sl + 0.008]
    l_rows = [[(-wx, y, z) for z in left_zs] for y in left_ys]
    s.strip_grid(l_rows, "lining", (1, 0, 0), uv_fn=lambda i, j: cloth_uv(l_rows[i][j][2], l_rows[i][j][1]), smooth=False)

    # Right lower wall (aft of door and forward of door)
    for seg_zs in ([z_back, -0.98, z_mid], [z_front, PANEL, z_fire]):
        r_rows = [[(wx, y, z) for z in seg_zs] for y in left_ys]
        s.strip_grid(r_rows, "lining", (-1, 0, 0), uv_fn=lambda i, j: cloth_uv(r_rows[i][j][2], r_rows[i][j][1]), smooth=False)

    # Boot cowl upper side cheeks (both sides, z_front..z_fire, from sl up to cowl_y(wx, z))
    # This eliminates the giant floating-panel gap on both sides of the panel!
    boot_zs = [z_front, 0.58, PANEL, 0.90, z_fire]
    for side in (-1, 1):
        b_rows = []
        for fy in (0.0, 0.5, 1.0):
            row = []
            for z in boot_zs:
                top = cowl_y(side * wx, min(z, 1.07)) + 0.012
                y = sl + (top - sl) * fy
                row.append((side * wx, y, z))
            b_rows.append(row)
        s.strip_grid(b_rows, "cowl_in", (-side, 0, 0),
                     uv_fn=lambda i, j: within(TEX_CRACKLE, j / (len(boot_zs) - 1), i / 2.0), smooth=False)

    # 4. REAR CABIN BULKHEAD (z = -1.45, completely closed floor to roof) & AFT SIDE TAPER
    # Above sill behind rear windows (z_rear_win..-1.45), close side corners solidly
    for side in (-1, 1):
        s.quad([(side * wx, sl, z_rear_win), (side * wx, rf + 0.01, z_rear_win),
                (side * wx, rf - 0.05, z_back), (side * wx, sl, z_back)],
               "lining", (-side, 0, 0),
               uvs=[within(TEX_CLOTH, 0, 0), within(TEX_CLOTH, 0, 1), within(TEX_CLOTH, 0.25, 1), within(TEX_CLOTH, 0.25, 0)])
    # Rear baggage bulkhead at z = z_back (extends slightly past walls/floor/roof so zero cracks)
    bk_pts = [(-wx - 0.015, fl - 0.015, z_back), (wx + 0.015, fl - 0.015, z_back),
              (wx + 0.015, rf - 0.04, z_back), (0.0, rf + 0.01, z_back), (-wx - 0.015, rf - 0.04, z_back)]
    s.quad(bk_pts, "lining", (0, 0, 1),
           uvs=[within(TEX_CLOTH, (p[0] + wx) / (2 * wx), (p[1] - fl) / (rf - fl)) for p in bk_pts])
    # Plywood baggage shelf & bulkhead stiffener trim
    s.box((-wx + 0.01, -0.34, z_back), (wx - 0.01, -0.31, -1.12), "wood", uv_area=TEX_WOOD)
    s.box((-wx + 0.02, 0.14, z_back), (wx - 0.02, 0.165, z_back + 0.02), "tube")

    # 5. ROOF, WING-ROOT HEADLINER & FRAMED SKYLIGHT (y = rf = 0.585)
    # Skylight opening: x in [-0.295, +0.295], z in [-0.08, +0.405]
    sk_x, sk_z0, sk_z1 = 0.295, -0.08, 0.405
    # Forward header strip (z = sk_z1 .. z_front + 0.02)
    s.quad([(-wx - 0.01, rf, sk_z1), (wx + 0.01, rf, sk_z1), (wx + 0.01, rf, z_front + 0.02), (-wx - 0.01, rf, z_front + 0.02)],
           "lining", (0, -1, 0), uvs=[within(TEX_CLOTH, 0, 0), within(TEX_CLOTH, 1, 0), within(TEX_CLOTH, 1, 0.2), within(TEX_CLOTH, 0, 0.2)])
    # Left & right roof side strips flanking the skylight (z = sk_z0..sk_z1)
    for side in (-1, 1):
        x0, x1 = (side * sk_x, side * (wx + 0.015))
        if x0 > x1:
            x0, x1 = x1, x0
        s.quad([(x0, rf, sk_z0), (x1, rf, sk_z0), (x1, rf, sk_z1), (x0, rf, sk_z1)],
               "lining", (0, -1, 0), uvs=[within(TEX_CLOTH, 0, 0), within(TEX_CLOTH, 0.25, 0), within(TEX_CLOTH, 0.25, 0.8), within(TEX_CLOTH, 0, 0.8)])
    # Aft laced headliner from z = sk_z0 back to z = z_back, sloping gently down at the turtledeck
    roof_zs = [sk_z0, -0.50, -0.96, z_rear_win, z_back]
    roof_ys = [rf, rf, rf, rf - 0.025, rf - 0.045]
    r_grid = [[(x, y, z) for x in (-wx - 0.015, -0.18, 0.0, 0.18, wx + 0.015)] for z, y in zip(roof_zs, roof_ys)]
    s.strip_grid(r_grid, "lining", (0, -1, 0),
                 uv_fn=lambda i, j: within(TEX_CLOTH, j / 4.0, i / 4.0), smooth=False)
    # Transverse headliner fabric rib bows aft of skylight
    for z, y in ((-0.28, rf - 0.008), (-0.72, rf - 0.008), (-1.16, rf - 0.015)):
        s.tube((-wx + 0.01, y, z), (wx - 0.01, y, z), 0.008, "tube", 8)

    # Skylight multi-step channel frame with rubber gasket, screw rows, and glass pane
    add_frame_channel(s, (-sk_x, rf, sk_z1), (sk_x, rf, sk_z1), (0, -1, 0), (0, 0, 1), width=0.016, depth=0.010, paint="tube")
    add_frame_channel(s, (-sk_x, rf, sk_z0), (sk_x, rf, sk_z0), (0, -1, 0), (0, 0, -1), width=0.028, depth=0.018, paint="tube", screws=6)
    add_frame_channel(s, (-sk_x, rf, sk_z0), (-sk_x, rf, sk_z1), (0, -1, 0), (-1, 0, 0), width=0.028, depth=0.018, paint="tube", screws=5)
    add_frame_channel(s, (sk_x, rf, sk_z0), (sk_x, rf, sk_z1), (0, -1, 0), (1, 0, 0), width=0.028, depth=0.018, paint="tube", screws=5)
    # Overhead diagonal roof cross-braces inside the skylight (classic Super Cub X-brace!)
    s.tube((-sk_x, rf - 0.005, sk_z1), (sk_x, rf - 0.005, sk_z0), 0.010, "tube", 8)
    s.tube((sk_x, rf - 0.005, sk_z1), (-sk_x, rf - 0.005, sk_z0), 0.010, "tube", 8)
    # Central gusset plate where skylight X-tubes meet
    s.box((-0.024, rf - 0.015, (sk_z0 + sk_z1) * 0.5 - 0.024), (0.024, rf + 0.002, (sk_z0 + sk_z1) * 0.5 + 0.024), "tube_dark")
    # Skylight glazing (inward-facing toward eye!)
    s.quad([(-sk_x - 0.01, rf + 0.006, sk_z0 - 0.01), (sk_x + 0.01, rf + 0.006, sk_z0 - 0.01),
            (sk_x + 0.01, rf + 0.006, sk_z1 + 0.01), (-sk_x - 0.01, rf + 0.006, sk_z1 + 0.01)],
           "", (0, -1, 0), "canopy_glass")

    # 6. PAINTED WELDED STEEL TRUSS TUBES, GUSSETS, RIBS & CABLES
    tx = wx - 0.016  # tubes stand proud inside the laced fabric!
    # Main wing carry-through spar tubes overhead
    for z_sp in (z_front, z_mid):
        s.tube((-tx, rf - 0.016, z_sp), (tx, rf - 0.016, z_sp), 0.0145, "tube", 12)
        for side in (-1, 1):
            # Welded corner gusset triangles at top of door/window posts
            s.quad([(side * tx, rf - 0.016, z_sp), (side * (tx - 0.075), rf - 0.016, z_sp), (side * tx, rf - 0.085, z_sp)],
                   "tube_dark", (0, 0, -1 if z_sp > 0 else 1), both=True)
            # Wing-root attachment bolt cluster
            s.screw((side * (tx - 0.026), rf - 0.032, z_sp - 0.012), (0, 0, -1), 0.0045, 0.0022)

    for side in (-1, 1):
        sx = side * tx
        # Upper & lower cabin longerons running full length
        s.tube((sx, rf - 0.014, z_front), (sx, rf - 0.045, z_back), 0.013, "tube", 10)
        s.tube((sx, fl + 0.018, z_fire), (sx, fl + 0.018, z_back), 0.014, "tube", 10)
        # Mid-height side longeron (skip right door bay z_mid..z_front because hatch_down carries it!)
        if side < 0:
            s.tube((sx, sl - 0.006, z_fire), (sx, sl - 0.006, z_back), 0.013, "tube", 10)
        else:
            s.tube((sx, sl - 0.006, z_fire), (sx, sl - 0.006, z_front), 0.013, "tube", 10)
            s.tube((sx, sl - 0.006, z_mid), (sx, sl - 0.006, z_back), 0.013, "tube", 10)
        # Vertical posts at front windscreen, mid pillar, and rear window
        s.tube((sx, fl + 0.018, z_front), (sx, rf - 0.014, z_front), 0.0111, "tube", 10)
        s.tube((sx, fl + 0.018, z_mid), (sx, rf - 0.014, z_mid), 0.014, "tube", 10)
        s.tube((sx, fl + 0.018, z_rear_win), (sx, rf - 0.032, z_rear_win), 0.013, "tube", 10)
        # Warren-truss diagonal steel braces visible against the laced cloth lining!
        diags = [
            ((sx, sl - 0.008, z_fire - 0.02), (sx, fl + 0.020, z_front)),
            ((sx, sl - 0.008, z_mid), (sx, fl + 0.020, -1.02)),
            ((sx, fl + 0.020, -1.02), (sx, sl - 0.008, z_rear_win)),
            ((sx, sl - 0.008, z_rear_win), (sx, rf - 0.042, z_back)),
        ]
        if side < 0:
            diags.append(((sx, fl + 0.020, z_front), (sx, sl - 0.008, 0.0)))
            diags.append(((sx, sl - 0.008, 0.0), (sx, fl + 0.020, z_mid)))
        for a, b in diags:
            s.tube(a, b, 0.011, "tube", 8)
        # Braided steel control cables running along lower wall with phenolic fairleads
        for y_cab in (fl + 0.055, fl + 0.082):
            s.tube((side * (wx - 0.024), y_cab, z_fire - 0.04), (side * (wx - 0.024), y_cab, z_back + 0.04), 0.0028, "metal", 6, caps=False)
        for z_cl in (0.62, 0.15, -0.35, -0.88):
            if side > 0 and z_mid < z_cl < z_front:
                continue
            s.box((side * (wx - 0.030) - 0.008, fl + 0.046, z_cl - 0.012),
                  (side * (wx - 0.030) + 0.008, fl + 0.092, z_cl + 0.012), "black")
        # Rounded padded dark-leather window sill rails (left full length, right aft of door)
        if side < 0:
            s.tube((side * (wx - 0.014), sl + 0.010, z_front), (side * (wx - 0.014), sl + 0.010, z_rear_win), 0.017, "leather", 12)
            # Thigh-height padded armrest / side console shelf along left wall
            s.box((-wx, -0.22, -0.45), (-wx + 0.045, -0.17, 0.42), "leather_dk")
            s.tube((-wx + 0.045, -0.17, -0.45), (-wx + 0.045, -0.17, 0.42), 0.011, "leather", 8)
        else:
            s.tube((side * (wx - 0.014), sl + 0.010, z_mid), (side * (wx - 0.014), sl + 0.010, z_rear_win), 0.017, "leather", 12)
            # Right thigh rail aft of door and small forward kick rail
            s.box((wx - 0.040, -0.22, -1.00), (wx, -0.17, z_mid), "leather_dk")

    # 7. ICONIC PA-18 WINDSCREEN V-BRACE TUBES & MULTI-SECTION WINDSCREEN FRAME
    # V-braces rise from welded mounts on the cowl deck (z=1.02) up to the front spar (z=0.455)
    for side in (-1, 1):
        v_bot = (side * 0.055, cowl_y(side * 0.055, 1.02) - 0.005, 1.02)
        v_top = (side * 0.295, rf - 0.018, z_front)
        s.tube(v_bot, v_top, 0.0095, "tube", 10)
        # Welded mounting flange & bolts at base and top of V-brace
        s.tube(v_bot, add(v_bot, (0, 0.016, -0.009)), 0.0135, "tube_dark", 8)
        s.tube(v_top, add(v_top, (0, -0.014, 0.009)), 0.0135, "tube_dark", 8)

    # Curved/faceted wrap-around windscreen glazing + rubber seals + screw rows
    # Windscreen spans from the cowl curve (z=1.06 at centre, wrapping smoothly back to front door post z=0.455)
    # up to the front carry-through beam (z=0.455, y=rf)
    ws_bottom = [
        (-wx, cowl_y(-wx, z_front), z_front),
        (-wx, cowl_y(-wx, 0.78), 0.78),
        (-wx, cowl_y(-wx, 1.06), 1.06),
        (-0.24, cowl_y(-0.24, 1.06), 1.06),
        (0.0, cowl_y(0.0, 1.06), 1.06),
        (0.24, cowl_y(0.24, 1.06), 1.06),
        (wx, cowl_y(wx, 1.06), 1.06),
        (wx, cowl_y(wx, 0.78), 0.78),
        (wx, cowl_y(wx, z_front), z_front),
    ]
    ws_top = [
        (-wx, rf, z_front),
        (-wx, rf, z_front),
        (-wx, rf, z_front),
        (-0.24, rf, z_front),
        (0.0, rf, z_front),
        (0.24, rf, z_front),
        (wx, rf, z_front),
        (wx, rf, z_front),
        (wx, rf, z_front),
    ]
    # Front sloped windscreen (segments 2..6) and side triangular/trapezoidal windscreen cheeks (0..2, 6..8)
    for i in range(len(ws_bottom) - 1):
        b0, b1 = ws_bottom[i], ws_bottom[i + 1]
        t0, t1 = ws_top[i], ws_top[i + 1]
        mid = scale(add(add(b0, b1), add(t0, t1)), 0.25)
        toward_eye = unit(sub(EYE, mid))
        if sub(t0, t1) == (0, 0, 0):
            s.quad([b0, b1, t0], "", toward_eye, "canopy_glass")
        else:
            s.quad([b0, b1, t1, t0], "", toward_eye, "canopy_glass")

    # Windscreen rubber perimeter trim & retaining channels with screw rows
    # Front top header under the wing leading edge
    add_frame_channel(s, (-wx, rf - 0.004, z_front), (wx, rf - 0.004, z_front), (0, -0.4, -0.9), (0, 1, 0), width=0.018, depth=0.012, paint="tube")
    # Front angled A-pillars (from cowl side corner z=1.06 up to top door post z=0.455)
    for side in (-1, 1):
        p_bot = (side * wx, cowl_y(side * wx, 1.06), 1.06)
        p_top = (side * wx, rf, z_front)
        add_frame_channel(s, p_bot, p_top, (-side * 0.65, -0.35, -0.65), (side * 0.3, -0.6, 0.7), width=0.024, depth=0.016, paint="tube", screws=3)
        # Base rubber glazing gasket along boot-cowl shoulder
        add_frame_channel(s, (side * wx, cowl_y(side * wx, z_front), z_front), p_bot, (-side * 0.8, 0.4, -0.3), (0, -1, 0), width=0.020, depth=0.012, paint="rubber", screws=4)
    # Front windscreen lower rubber seal along cowl top
    for i in range(2, 6):
        add_frame_channel(s, ws_bottom[i], ws_bottom[i + 1], (0, 0.5, -0.85), (0, -1, 0), width=0.018, depth=0.012, paint="rubber", screws=2)

    # 8. LEFT FRONT WINDOW & BOTH REAR WINDOWS (rubber channel frames + screw rows + inward canopy_glass)
    # Left front fixed window (z_mid..z_front, sl..rf)
    add_frame_channel(s, (-wx, sl, z_front), (-wx, rf, z_front), (1, 0, 0), (0, 0, 1), width=0.026, depth=0.016, paint="tube", screws=5)
    add_frame_channel(s, (-wx, sl, z_mid), (-wx, rf, z_mid), (1, 0, 0), (0, 0, -1), width=0.026, depth=0.016, paint="tube", screws=5)
    add_frame_channel(s, (-wx, rf, z_mid), (-wx, rf, z_front), (1, 0, 0), (0, 1, 0), width=0.022, depth=0.015, paint="tube", screws=7)
    add_frame_channel(s, (-wx, sl, z_mid), (-wx, sl, z_front), (1, 0, 0), (0, -1, 0), width=0.020, depth=0.014, paint="rubber", screws=0)
    s.quad([(-wx - 0.004, sl - 0.01, z_front + 0.01), (-wx - 0.004, rf + 0.01, z_front + 0.01),
            (-wx - 0.004, rf + 0.01, z_mid - 0.01), (-wx - 0.004, sl - 0.01, z_mid - 0.01)], "", (1, 0, 0), "canopy_glass")

    # Right door jamb rubber weather-stripping frame (surrounds hatch_up & hatch_down!)
    add_frame_channel(s, (wx, fl, z_front), (wx, rf, z_front), (-1, 0, 0), (0, 0, 1), width=0.026, depth=0.016, paint="tube", screws=6)
    add_frame_channel(s, (wx, fl, z_mid), (wx, rf, z_mid), (-1, 0, 0), (0, 0, -1), width=0.026, depth=0.016, paint="tube", screws=6)
    add_frame_channel(s, (wx, rf, z_mid), (wx, rf, z_front), (-1, 0, 0), (0, 1, 0), width=0.022, depth=0.015, paint="tube", screws=6)
    # Rubber threshold strip at bottom of right door opening
    s.box((wx - 0.022, fl, z_mid), (wx + 0.005, fl + 0.024, z_front), "rubber")

    # Rear left & right side windows (z_rear_win..z_mid)
    for side in (-1, 1):
        x = side * wx
        ni = (-side, 0, 0)
        add_frame_channel(s, (x, sl, z_rear_win), (x, rf - 0.025, z_rear_win), ni, (0, 0, -1), width=0.024, depth=0.015, paint="tube", screws=4)
        add_frame_channel(s, (x, rf - 0.025, z_rear_win), (x, rf, z_mid), ni, (0, 1, 0), width=0.022, depth=0.015, paint="tube", screws=6)
        add_frame_channel(s, (x, sl, z_rear_win), (x, sl, z_mid), ni, (0, -1, 0), width=0.020, depth=0.014, paint="rubber", screws=0)
        s.quad([(x + side * 0.004, sl - 0.01, z_mid + 0.01), (x + side * 0.004, rf + 0.01, z_mid + 0.01),
                (x + side * 0.004, rf - 0.01, z_rear_win - 0.01), (x + side * 0.004, sl - 0.01, z_rear_win - 0.01)], "", ni, "canopy_glass")


def build_folding_door():
    """Authentic Super Cub two-piece right-side folding door:
    - hatch_up: hinged at top (y=ROOF_Y), swings UP under the wing
    - hatch_down: hinged at floor (y=FLOOR_Y), swings DOWN out of the way
    When closed (doors[1]==0), overlaps the right door jamb cleanly with zero gaps."""
    wx = WALL_X
    sl = SILL
    rf = ROOF_Y
    fl = FLOOR_Y
    z0, z1 = -0.51, 0.46

    up = Part("hatch_up", (wx + 0.005, rf, 0.0))
    # Window pane (inward facing, overlaps slightly into frame so zero rays leak)
    up.quad([(wx + 0.003, sl - 0.010, z1 + 0.006), (wx + 0.003, rf + 0.008, z1 + 0.006),
             (wx + 0.003, rf + 0.008, z0 - 0.006), (wx + 0.003, sl - 0.010, z0 - 0.006)], "", (-1, 0, 0), "canopy_glass")
    # Tubular green window frame + rubber glazing gasket + screw row
    for a, b in [((wx - 0.006, sl + 0.006, z1 - 0.008), (wx - 0.006, rf - 0.010, z1 - 0.008)),
                 ((wx - 0.006, sl + 0.006, z0 + 0.008), (wx - 0.006, rf - 0.010, z0 + 0.008)),
                 ((wx - 0.006, sl + 0.008, z1 - 0.008), (wx - 0.006, sl + 0.008, z0 + 0.008)),
                 ((wx - 0.006, rf - 0.010, z1 - 0.008), (wx - 0.006, rf - 0.010, z0 + 0.008))]:
        up.tube(a, b, 0.011, "tube", 8)
    # Rubber bottom weather seal & small chrome window latch handle
    up.box((wx - 0.016, sl - 0.004, z0), (wx + 0.008, sl + 0.012, z1), "rubber")
    up.box((wx - 0.028, sl + 0.016, 0.16), (wx - 0.008, sl + 0.044, 0.25), "metal_worn")
    up.tube((wx - 0.026, sl + 0.030, 0.22), (wx - 0.052, sl + 0.026, 0.14), 0.006, "chrome", 8)
    for zs in (-0.42, -0.22, -0.02, 0.18, 0.38):
        up.screw((wx - 0.016, sl + 0.012, zs), (-1, 0, 0), 0.0032, 0.0016)

    down = Part("hatch_down", (wx + 0.005, fl, 0.0))
    # Solid lower door inner laced-cloth panel (overlaps jamb slightly for watertight seal)
    d_pts = [(wx, fl - 0.010, z1 + 0.008), (wx, sl + 0.010, z1 + 0.008),
             (wx, sl + 0.010, z0 - 0.008), (wx, fl - 0.010, z0 - 0.008)]
    down.quad(d_pts, "lining", (-1, 0, 0),
              uvs=[within(TEX_CLOTH, 0.0, 0.0), within(TEX_CLOTH, 0.0, 1.0), within(TEX_CLOTH, 0.72, 1.0), within(TEX_CLOTH, 0.72, 0.0)])
    # Exterior backing on lower door so if viewed edge-on when folded it's solid
    down.quad([(wx + 0.014, p[1], p[2]) for p in d_pts], "red", (1, 0, 0))
    # Green welded tubular inner frame + diagonal cross-tube
    for a, b in [((wx - 0.010, fl + 0.016, z1 - 0.014), (wx - 0.010, sl - 0.008, z1 - 0.014)),
                 ((wx - 0.010, fl + 0.016, z0 + 0.014), (wx - 0.010, sl - 0.008, z0 + 0.014)),
                 ((wx - 0.010, fl + 0.016, z1 - 0.014), (wx - 0.010, fl + 0.016, z0 + 0.014)),
                 ((wx - 0.010, sl - 0.008, z1 - 0.014), (wx - 0.010, sl - 0.008, z0 + 0.014)),
                 ((wx - 0.010, fl + 0.016, z1 - 0.014), (wx - 0.010, sl - 0.008, z0 + 0.014))]:
        down.tube(a, b, 0.010, "tube", 8)
    # Rounded padded dark leather sill/armrest rail along top of lower door
    down.tube((wx - 0.012, sl + 0.008, z1 - 0.008), (wx - 0.012, sl + 0.008, z0 + 0.008), 0.017, "leather", 12)
    # Door latch mechanism, chrome lever with red lock tab, and leather pull strap
    down.box((wx - 0.026, sl - 0.075, 0.24), (wx - 0.006, sl - 0.018, 0.36), "panel")
    down.tube((wx - 0.026, sl - 0.045, 0.32), (wx - 0.044, sl - 0.045, 0.22), 0.006, "chrome", 8)
    down.box((wx - 0.046, sl - 0.056, 0.20), (wx - 0.036, sl - 0.034, 0.23), "knob")
    # Leather pull strap
    down.box((wx - 0.024, sl - 0.14, -0.08), (wx - 0.012, sl - 0.04, 0.08), "leather")
    down.screw((wx - 0.024, sl - 0.06, -0.06), (-1, 0, 0), 0.004, 0.002)
    down.screw((wx - 0.024, sl - 0.06, 0.06), (-1, 0, 0), 0.004, 0.002)
    # Hinge knuckles along bottom edge
    for zh in (-0.34, 0.28):
        down.tube((wx - 0.006, fl + 0.012, zh - 0.035), (wx - 0.006, fl + 0.012, zh + 0.035), 0.009, "metal", 8)

    return [up, down]


def add_dial(s, name, x, y, r, bezel_paint="black"):
    """Recessed working instrument with multi-step 3D bezel proud of panel, 4 corner screws,
    and nozzle_hot dial face sitting cleanly in front of the panel board."""
    z = PANEL
    n = 28
    place = lambda k, q: (x + q * r * math.sin(k / n * math.tau), y + q * r * math.cos(k / n * math.tau))
    uv = lambda k: within(DIALS[name], 0.5 + 0.5 * math.sin(k / n * math.tau), 0.5 - 0.5 * math.cos(k / n * math.tau))
    # Printed face sits 2.2 mm in front of panel plane so it is NEVER occluded by the panel board;
    # raised bezel rises to z - 0.014 around it for deep realistic instrument recess!
    s.quad([(*place(k, 1.00), z - 0.0022) for k in range(n)], "", (0, 0, -1), material="nozzle_hot", uvs=[uv(k) for k in range(n)])
    steps = [
        (0.99, -0.0022, 1.01, -0.0135, "black"),
        (1.01, -0.0135, 1.07, -0.0150, bezel_paint),
        (1.07, -0.0150, 1.12, -0.0125, "metal_worn" if name == "slip" else "panel"),
        (1.12, -0.0125, 1.16,  0.0000, bezel_paint),
    ]
    for step_i, (q0, dz0, q1, dz1, col) in enumerate(steps):
        for k in range(n):
            a = (*place(k, q0), z + dz0)
            b = (*place(k + 1, q0), z + dz0)
            c = (*place(k + 1, q1), z + dz1)
            d = (*place(k, q1), z + dz1)
            mid_ang = (k + 0.5) / n * math.tau
            if step_i == 0:
                out = (-math.sin(mid_ang), -math.cos(mid_ang), -0.25)
            elif step_i == 1:
                out = (0.0, 0.0, -1.0)
            else:
                out = (math.sin(mid_ang), math.cos(mid_ang), -0.5)
            s.quad([a, b, c, d], col, out)
    # 4 corner mounting ears & stainless countersunk screws
    for ang_deg in (45, 135, 225, 315):
        ang = math.radians(ang_deg)
        sx, sy = x + r * 1.17 * math.sin(ang), y + r * 1.17 * math.cos(ang)
        s.screw((sx, sy, z - 0.001), (0, 0, -1), r=0.0034, depth=0.0022)
    # Subtle dial cover glass disc recessed inside bezel lip (in front of needles)
    s.quad([(*place(k, 0.99), z - 0.0115) for k in range(n)], "", (0, 0, -1), material="canopy_glass")


def make_needle(name, x, y, r, back=0.26, wide=0.046, paint="needle", up=0.0075, hub=0.0055):
    """Balanced instrument pointer with central cap, moving cleanly in front of dial face (z - 0.0022)
    and behind dial cover glass (z - 0.0115)."""
    z = PANEL - up
    p = Part("live_" + name, (x, y, z))
    pts = [
        (x - wide * r, y - back * r, z),
        (x - wide * r * 0.85, y + 0.62 * r, z),
        (x, y + 0.88 * r, z),
        (x + wide * r * 0.85, y + 0.62 * r, z),
        (x + wide * r, y - back * r, z),
    ]
    p.quad(pts, paint, (0, 0, -1))
    p.disc((x, y, z - 0.0012), (0, 0, -1), hub, "black", sides=10)
    p.disc((x, y, z - 0.0018), (0, 0, -1), hub * 0.45, "brass", sides=8)
    return p


def build_panel_and_instruments(s):
    """Crackle-paint aluminium main panel + varnished Sitka-spruce wood lower fascia,
    stitched padded leather glareshield coaming with post-lights, 7 live dials, VHF radio,
    switches, circuit breakers, mixture/carb/primer knobs, overhead wet compass, wing-root fuel sight tube."""
    wx = WALL_X
    parts = []

    # 1. MAIN CRACKLE-PAINT INSTRUMENT PANEL (x in [-wx, wx], y in [0.005, cowl_y(x, PANEL)])
    xs = [-wx, -0.30, -0.18, 0.0, 0.18, 0.30, wx]
    # Main upper board (crackle charcoal aluminium)
    p_rows = []
    for fy in (0.0, 0.5, 1.0):
        row = []
        for x in xs:
            top = cowl_y(x, PANEL) - 0.006
            y = 0.005 + (top - 0.005) * fy
            row.append((x, y, PANEL))
        p_rows.append(row)
    s.strip_grid(p_rows, "panel", (0, 0, -1),
                 uv_fn=lambda i, j: within(TEX_CRACKLE, (xs[j] + wx) / (2 * wx), 1.0 - i / 2.0), smooth=False)

    # Lower varnished Sitka-spruce wood switch fascia (y in [-0.105, 0.005])
    w_pts = [(-wx, -0.105, PANEL - 0.004), (wx, -0.105, PANEL - 0.004), (wx, 0.006, PANEL - 0.004), (-wx, 0.006, PANEL - 0.004)]
    s.quad(w_pts, "wood", (0, 0, -1),
           uvs=[within(TEX_WOOD, 0.0, 1.0), within(TEX_WOOD, 1.0, 1.0), within(TEX_WOOD, 1.0, 0.0), within(TEX_WOOD, 0.0, 0.0)])
    # Lower panel return lip & brushed metal trim moulding between crackle board and wood fascia
    s.box((-wx, -0.112, PANEL - 0.006), (wx, -0.103, PANEL + 0.035), "wood", uv_area=TEX_WOOD)
    s.box((-wx, 0.003, PANEL - 0.009), (wx, 0.011, PANEL), "metal_worn")
    for x in (-0.33, -0.18, 0.0, 0.18, 0.33):
        s.screw((x, 0.007, PANEL - 0.009), (0, 0, -1), 0.0032, 0.0016)
    # Side vertical brushed-metal trim strips where panel meets boot cowl
    for side in (-1, 1):
        s.box((side * (wx - 0.010) - 0.008, -0.105, PANEL - 0.008), (side * (wx - 0.010) + 0.008, cowl_y(side * wx, PANEL), PANEL), "metal")

    # 2. PADDED STITCHED LEATHER GLARESHIELD COAMING & ANTI-GLARE TOP COWL DECK
    # Extends cleanly from PANEL - 0.036 back to windscreen foot z = 1.07, staying strictly below 5.3 deg nose line!
    gs_zs = [PANEL - 0.036, PANEL - 0.014, PANEL + 0.04, 0.88, 1.07]
    gs_rows = []
    for z in gs_zs:
        row = []
        for x in xs:
            if z < PANEL:
                # Rounded rolled lip overhang
                dy = 0.008 if z < PANEL - 0.024 else 0.014
                row.append((x, cowl_y(x, PANEL) + dy, z))
            else:
                row.append((x, cowl_y(x, z) + 0.006, z))
        gs_rows.append(row)
    s.strip_grid(gs_rows, "leather_dk", (0, 1, -0.25),
                 uv_fn=lambda i, j: within(TEX_LEATHER, (xs[j] + wx) / (2 * wx), i / (len(gs_zs) - 1)), smooth=True)
    # Front rolled brow & underside lip of glare shield (encloses panel top tightly)
    for j in range(len(xs) - 1):
        x0, x1 = xs[j], xs[j + 1]
        y0, y1 = cowl_y(x0, PANEL), cowl_y(x1, PANEL)
        # Front leather roll
        s.quad([(x0, y0 + 0.008, PANEL - 0.036), (x1, y1 + 0.008, PANEL - 0.036),
                (x1, y1 - 0.012, PANEL - 0.036), (x0, y0 - 0.012, PANEL - 0.036)], "leather_dk", (0, 0, -1),
               uvs=[within(TEX_LEATHER, 0, 0), within(TEX_LEATHER, 0.3, 0), within(TEX_LEATHER, 0.3, 0.2), within(TEX_LEATHER, 0, 0.2)])
        # Underside return to panel face
        s.quad([(x0, y0 - 0.012, PANEL - 0.036), (x1, y1 - 0.012, PANEL - 0.036),
                (x1, y1 - 0.012, PANEL + 0.002), (x0, y0 - 0.012, PANEL + 0.002)], "black", (0, -1, 0))
    # Two miniature hooded instrument post-lights under the glare-shield lip (glow softly warm amber at night!)
    for lx in (-0.11, 0.11):
        ly = cowl_y(lx, PANEL) - 0.015
        s.tube((lx, ly, PANEL - 0.028), (lx, ly, PANEL - 0.004), 0.008, "black", 8)
        s.disc((lx, ly - 0.006, PANEL - 0.018), (0, -0.7, 0.7), 0.006, "lamp", sides=8, material="nozzle_hot")

    # 3. SEVEN WORKING INSTRUMENTS (3-1/8" primary row + 2-1/4" secondary row)
    big, mid, sml = 0.047, 0.037, 0.033
    layout = [
        ("speed",  -0.118, 0.184, big, "black"),
        ("height",  0.000, 0.200, big, "black"),
        ("rpm",     0.118, 0.184, big, "black"),
        ("climb",  -0.238, 0.116, mid, "black"),
        ("fuel",   -0.118, 0.072, sml, "black"),
        ("slip",    0.000, 0.076, mid, "metal"),
        ("oil",     0.238, 0.116, mid, "black"),
    ]
    for name, x, y, r, bcol in layout:
        add_dial(s, name, x, y, r, bcol)
        if name == "slip":
            ball = Part("live_ball", (x, y - 0.0068, PANEL - 0.0062))
            ball.disc((x, y - 0.0068, PANEL - 0.0062), (0, 0, -1), 0.0065, "black", sides=12)
            parts.append(ball)
        elif name == "height":
            parts.append(make_needle("height", x, y, r, up=0.0078))
            parts.append(make_needle("thousands", x, y, r * 0.62, wide=0.088, up=0.0052, hub=0.0045))
        else:
            parts.append(make_needle(name, x, y, r, up=0.0072))

    # 4. COMPACT VHF COMM RADIO ON LOWER-RIGHT OF MAIN PANEL (x = 0.07..0.195, y = 0.025..0.095)
    rx0, rx1, ry0, ry1 = 0.072, 0.192, 0.024, 0.094
    s.box((rx0, ry0, PANEL - 0.012), (rx1, ry1, PANEL + 0.002), "black")
    s.quad([(rx0 + 0.004, ry0 + 0.004, PANEL - 0.0125), (rx1 - 0.004, ry0 + 0.004, PANEL - 0.0125),
            (rx1 - 0.004, ry1 - 0.004, PANEL - 0.0125), (rx0 + 0.004, ry1 - 0.004, PANEL - 0.0125)],
           "panel", (0, 0, -1), material="nozzle_hot",
           uvs=[within(TEX_RADIO, 0, 1), within(TEX_RADIO, 1, 1), within(TEX_RADIO, 1, 0), within(TEX_RADIO, 0, 0)])
    # Dual concentric knurled tuning knobs + volume knob
    for kx, kr, kl in ((rx0 + 0.022, 0.009, 0.018), (rx1 - 0.024, 0.011, 0.020)):
        s.tube((kx, ry0 + 0.020, PANEL - 0.012), (kx, ry0 + 0.020, PANEL - 0.012 - kl), kr, "black", 10)
        s.tube((kx, ry0 + 0.020, PANEL - 0.012 - kl), (kx, ry0 + 0.020, PANEL - 0.012 - kl - 0.006), kr * 0.65, "metal_worn", 10)

    # 5. LOWER WOOD SWITCH FASCIA: IGNITION KEY, 5 TOGGLE SWITCHES, CIRCUIT BREAKERS, MIXTURE/CARB/PRIMER, DATA PLATE
    # Engraved placard strip above switches & separate placard above Mixture/Carb/Primer knobs
    s.quad([(-0.34, -0.028, PANEL - 0.0052), (0.06, -0.028, PANEL - 0.0052), (0.06, -0.002, PANEL - 0.0052), (-0.34, -0.002, PANEL - 0.0052)],
           "panel", (0, 0, -1), uvs=[within(TEX_PLACARD, 0, 1), within(TEX_PLACARD, 1, 1), within(TEX_PLACARD, 1, 0), within(TEX_PLACARD, 0, 0)])
    s.quad([(0.08, -0.028, PANEL - 0.0052), (0.28, -0.028, PANEL - 0.0052), (0.28, -0.002, PANEL - 0.0052), (0.08, -0.002, PANEL - 0.0052)],
           "panel", (0, 0, -1), uvs=[within(TEX_KNOBPLATE, 0, 1), within(TEX_KNOBPLATE, 1, 1), within(TEX_KNOBPLATE, 1, 0), within(TEX_KNOBPLATE, 0, 0)])
    # Ignition key switch (far left of wood fascia) with brass key & red leather fob
    ix, iy = -0.320, -0.056
    s.tube((ix, iy, PANEL - 0.004), (ix, iy, PANEL - 0.014), 0.014, "chrome", 10)
    s.box((ix - 0.003, iy - 0.012, PANEL - 0.032), (ix + 0.003, iy + 0.012, PANEL - 0.013), "brass")
    s.box((ix - 0.007, iy - 0.048, PANEL - 0.030), (ix + 0.007, iy - 0.016, PANEL - 0.026), "knob")
    # 5 chrome toggle switches (MASTER, MAG L, MAG R, NAV, LAND)
    for k, sx in enumerate((-0.268, -0.232, -0.196, -0.160, -0.124)):
        sy = -0.050
        s.tube((sx, sy, PANEL - 0.004), (sx, sy, PANEL - 0.011), 0.0065, "chrome", 6)
        up_on = k < 3
        tip = (sx, sy + (0.010 if up_on else -0.009), PANEL - 0.028)
        s.tube((sx, sy, PANEL - 0.010), tip, 0.0032, "chrome", 8)
    # 6 push-pull circuit breakers
    for k in range(6):
        cx = -0.075 + k * 0.024
        cy = -0.052
        s.tube((cx, cy, PANEL - 0.004), (cx, cy, PANEL - 0.011), 0.0065, "metal", 8)
        s.tube((cx, cy, PANEL - 0.011), (cx, cy, PANEL - 0.019), 0.0052, "black", 8)
    # Red Mixture knob, Black Carb-Heat knob, Brass Primer pump on lower-right wood fascia
    for kx, ky, r_k, col, stem_l in (
        (0.115, -0.058, 0.014, "knob", 0.034),
        (0.175, -0.058, 0.014, "black", 0.034),
        (0.240, -0.058, 0.013, "brass", 0.028),
    ):
        s.tube((kx, ky, PANEL - 0.004), (kx, ky, PANEL - 0.010), 0.011, "chrome", 10)
        s.tube((kx, ky, PANEL - 0.009), (kx, ky, PANEL - stem_l), 0.0045, "chrome", 8)
        s.tube((kx, ky, PANEL - stem_l), (kx, ky, PANEL - stem_l - 0.016), r_k, col, 12, r2=r_k * 0.92)
    # Riveted PA-18 data plate on lower-left below climb gauge
    s.quad([(-0.33, 0.020, PANEL - 0.002), (-0.19, 0.020, PANEL - 0.002), (-0.19, 0.052, PANEL - 0.002), (-0.33, 0.052, PANEL - 0.002)],
           "panel", (0, 0, -1), uvs=[within(TEX_DATAPLATE, 0, 1), within(TEX_DATAPLATE, 1, 1), within(TEX_DATAPLATE, 1, 0), within(TEX_DATAPLATE, 0, 0)])

    # 6. OVERHEAD WET MAGNETIC COMPASS AT TOP CENTRE OF WINDSCREEN (y = 0.518, z = 0.565, +8.5 deg UP!)
    cx, cy, cz = 0.0, 0.518, 0.565
    # Bracket bolted to top windscreen header
    s.box((-0.024, cy + 0.026, cz - 0.012), (0.024, ROOF_Y - 0.002, cz + 0.014), "panel")
    s.tube((-0.026, ROOF_Y - 0.016, 0.455), (-0.018, cy + 0.026, cz), 0.006, "tube_dark", 6)
    s.tube(( 0.026, ROOF_Y - 0.016, 0.455), ( 0.018, cy + 0.026, cz), 0.006, "tube_dark", 6)
    # Open-front crackle-black compass housing cavity so the live rotating drum is clearly visible!
    s.box((-0.036, cy - 0.026, cz + 0.014), (0.036, cy + 0.028, cz + 0.030), "panel")  # rear backplate
    s.box((-0.036, cy - 0.026, cz - 0.026), (-0.024, cy + 0.028, cz + 0.016), "panel")  # left wall
    s.box(( 0.024, cy - 0.026, cz - 0.026), ( 0.036, cy + 0.028, cz + 0.016), "panel")  # right wall
    s.box((-0.036, cy + 0.016, cz - 0.026), ( 0.036, cy + 0.028, cz + 0.016), "panel")  # top wall
    s.box((-0.036, cy - 0.026, cz - 0.026), ( 0.036, cy - 0.014, cz + 0.016), "panel")  # bottom wall
    # Vertical bright yellow lubber wire & front glass
    s.tube((0.0, cy - 0.015, cz - 0.0265), (0.0, cy + 0.016, cz - 0.0265), 0.0014, "tip", 4)
    s.quad([(-0.025, cy - 0.015, cz - 0.0255), (0.025, cy - 0.015, cz - 0.0255),
            (0.025, cy + 0.016, cz - 0.0255), (-0.025, cy + 0.016, cz - 0.0255)], "", (0, 0, -1), "canopy_glass")
    # Deviation card holder underneath compass
    s.box((-0.034, cy - 0.044, cz - 0.026), (0.034, cy - 0.026, cz - 0.018), "metal")
    s.quad([(-0.031, cy - 0.042, cz - 0.0265), (0.031, cy - 0.042, cz - 0.0265),
            (0.031, cy - 0.028, cz - 0.0265), (-0.031, cy - 0.028, cz - 0.0265)],
           "white", (0, 0, -1), uvs=[within(TEX_COMPCARD, 0, 1), within(TEX_COMPCARD, 1, 1), within(TEX_COMPCARD, 1, 0), within(TEX_COMPCARD, 0, 0)])
    # Live rotating compass drum card!
    comp = Part("live_compass", (cx, cy, cz))
    r_c = 0.021
    n_c = 24
    for k in range(n_c):
        a0 = (k - n_c / 2) / n_c * math.tau
        a1 = (k + 1 - n_c / 2) / n_c * math.tau
        p00 = (cx + r_c * math.sin(a0), cy - 0.013, cz - r_c * math.cos(a0))
        p10 = (cx + r_c * math.sin(a1), cy - 0.013, cz - r_c * math.cos(a1))
        p11 = (cx + r_c * math.sin(a1), cy + 0.013, cz - r_c * math.cos(a1))
        p01 = (cx + r_c * math.sin(a0), cy + 0.013, cz - r_c * math.cos(a0))
        u0, u1 = k / n_c, (k + 1) / n_c
        out_n = (math.sin((a0 + a1) * 0.5), 0.0, -math.cos((a0 + a1) * 0.5))
        comp.quad([p00, p10, p11, p01], "black", out_n, material="nozzle_hot",
                  uvs=[within(DIALS["compass"], u0, 0.78), within(DIALS["compass"], u1, 0.78),
                       within(DIALS["compass"], u1, 0.22), within(DIALS["compass"], u0, 0.22)])
    parts.append(comp)

    # 7. ICONIC LEFT WING-ROOT SIGHT-TUBE FUEL GAUGE (clamped directly onto the left front steel cabin post!)
    fx, fz = -wx + 0.026, 0.432
    # Top & bottom brushed-brass banjo fittings clamped straight onto the front-left green truss post
    s.tube((fx, 0.435, fz), (fx, 0.452, fz), 0.0085, "brass", 10, caps=True)
    s.tube((fx, 0.548, fz), (fx, 0.568, fz), 0.0085, "brass", 10, caps=True)
    s.tube((fx, 0.558, fz), (-wx + 0.014, 0.562, 0.455), 0.006, "brass", 6)
    s.tube((fx, 0.443, fz), (-wx + 0.014, 0.443, 0.455), 0.006, "brass", 6)
    # Protective slotted white calibration backing + thin red fuel float rod + graduation rings
    s.tube((fx - 0.003, 0.450, fz), (fx - 0.003, 0.550, fz), 0.0042, "white", 8)
    s.tube((fx + 0.002, 0.452, fz), (fx + 0.002, 0.522, fz), 0.0028, "knob", 8)
    for gy in (0.470, 0.492, 0.514, 0.536):
        s.tube((fx, gy - 0.001, fz), (fx, gy + 0.001, fz), 0.0056, "black", 8)

    return parts


def build_controls_and_seats(s):
    """Dual sticks in pleated leather boots, left-wall throttle quadrant, elevator trim crank,
    flap lever, dual rudder pedals, front & rear seats with harness straps & headrest,
    map pocket with Alaska chart, thermos in bungee cradle, and rear baggage bungees."""
    wx = WALL_X
    fl = FLOOR_Y
    parts = []

    # 1. DUAL RUDDER PEDALS (left & right animated parts) + REAR PEDALS
    for side, tag in ((-1, "_l"), (1, "_r")):
        px = side * 0.135
        ped = Part("pedal" + tag, (px, fl + 0.02, 0.87))
        # Twin vertical welded steel tubes + diamond-tread foot bar + heel brake pad
        ped.tube((px - 0.036, fl + 0.02, 0.87), (px - 0.036, fl + 0.22, 0.90), 0.009, "tube", 8)
        ped.tube((px + 0.036, fl + 0.02, 0.87), (px + 0.036, fl + 0.22, 0.90), 0.009, "tube", 8)
        ped.box((px - 0.050, fl + 0.17, 0.885), (px + 0.050, fl + 0.23, 0.912), "metal_worn")
        ped.box((px - 0.034, fl + 0.06, 0.865), (px + 0.034, fl + 0.12, 0.888), "metal")
        # Pushrod going forward to firewall boot
        ped.tube((px, fl + 0.05, 0.88), (px, fl + 0.05, 1.07), 0.007, "metal", 6)
        parts.append(ped)
        # Rear passenger rudder pedals beside the front seat
        s.tube((side * 0.22, fl + 0.02, -0.02), (side * 0.22, fl + 0.18, 0.02), 0.009, "tube", 8)
        s.box((side * 0.22 - 0.038, fl + 0.14, 0.005), (side * 0.22 + 0.038, fl + 0.19, 0.025), "metal")

    # 2. DUAL STICKS IN STITCHED PLEATED LEATHER DUST BOOTS (front & rear)
    def add_stick_boot(z_base):
        # Brushed steel retaining flange with 8 screws on the floorboard
        s.tube((0, fl + 0.001, z_base), (0, fl + 0.010, z_base), 0.072, "metal_worn", 16)
        for k in range(8):
            a = k / 8 * math.tau
            s.screw((0.062 * math.cos(a), fl + 0.010, z_base + 0.062 * math.sin(a)), (0, 1, 0), 0.0032, 0.0016)
        # Sculpted 4-pleat leather dust boot tapering up around the stick shaft
        pleats = [(0.008, 0.058), (0.026, 0.044), (0.042, 0.052), (0.060, 0.036), (0.076, 0.042), (0.095, 0.026), (0.112, 0.020)]
        b_rings = [[(r * math.cos(k / 14 * math.tau), fl + dy, z_base + r * math.sin(k / 14 * math.tau)) for k in range(14)] for dy, r in pleats]
        s.loft(b_rings, "leather", uv=lambda i, k: within(TEX_LEATHER, (k % 14) / 14, i / (len(pleats) - 1)))

    for name, z_b in (("stick", 0.36), ("stick_rear", -0.48)):
        add_stick_boot(z_b)
        st = Part(name, (0.0, fl + 0.02, z_b))
        # Curved sage-green steel shaft angling slightly back toward pilot's hand
        pts = [(0.0, fl + 0.02, z_b), (0.0, fl + 0.18, z_b - 0.018), (0.0, fl + 0.34, z_b - 0.048), (0.0, -0.14, z_b - 0.058)]
        st.sweep_path(pts, [0.013, 0.013, 0.013, 0.013], "tube", sides=10)
        # Chrome collar + contoured ribbed black rubber grip + red PTT top button
        g0 = (0.0, -0.145, z_b - 0.058)
        g1 = (0.0, -0.025, z_b - 0.068)
        st.tube(g0, add(g0, (0, 0.012, -0.001)), 0.016, "chrome", 10)
        grip_pts = [lerp3(g0, g1, t) for t in (0.08, 0.25, 0.45, 0.65, 0.85, 1.0)]
        grip_r = [0.016, 0.0195, 0.0185, 0.020, 0.0195, 0.017]
        st.sweep_path(grip_pts, grip_r, "rubber", sides=12)
        st.tube(g1, add(g1, (0, 0.010, -0.002)), 0.008, "knob", 10)
        parts.append(st)

    # 3. LEFT-WALL THROTTLE QUADRANT, ELEVATOR TRIM CRANK & FLAP LEVER
    # Throttle quadrant housing bolted to left wall at thigh/hip height
    tx_q, ty_q, tz_q = -wx + 0.022, -0.14, 0.26
    s.box((-wx, ty_q - 0.045, tz_q - 0.095), (tx_q + 0.012, ty_q + 0.055, tz_q + 0.095), "panel")
    s.box((tx_q + 0.010, ty_q + 0.036, tz_q - 0.088), (tx_q + 0.016, ty_q + 0.054, tz_q + 0.088), "metal_worn")
    # Slotted gate & engraved THROTTLE OPEN/CLOSE placard facing inward
    s.quad([(tx_q + 0.013, ty_q - 0.038, tz_q - 0.088), (tx_q + 0.013, ty_q + 0.034, tz_q - 0.088),
            (tx_q + 0.013, ty_q + 0.034, tz_q + 0.088), (tx_q + 0.013, ty_q - 0.038, tz_q + 0.088)],
           "panel", (1, 0, 0), uvs=[within(TEX_QUADPLATE, 0, 1), within(TEX_QUADPLATE, 0, 0), within(TEX_QUADPLATE, 1, 0), within(TEX_QUADPLATE, 1, 1)])
    # Friction star-knob on quadrant side
    s.tube((tx_q + 0.012, ty_q - 0.01, tz_q), (tx_q + 0.032, ty_q - 0.01, tz_q), 0.014, "black", 10)
    # Moving throttle lever (pivot at (tx_q + 0.004, ty_q, tz_q), lever length 0.135 m up to grip!)
    th = Part("throttle", (tx_q + 0.004, ty_q, tz_q))
    th.tube((tx_q + 0.004, ty_q, tz_q), (tx_q + 0.018, ty_q + 0.135, tz_q), 0.0065, "chrome", 8)
    # Cylindrical ribbed black grip knob with brushed end-caps
    th.tube((tx_q + 0.006, ty_q + 0.135, tz_q), (tx_q + 0.056, ty_q + 0.135, tz_q), 0.017, "rubber", 12)
    th.disc((tx_q + 0.057, ty_q + 0.135, tz_q), (1, 0, 0), 0.013, "metal_worn", 10)
    parts.append(th)

    # Elevator Trim Crank on left wall just aft of throttle (classic PA-18 drum, slot indicator & crank!)
    tr_x, tr_y, tr_z = -wx + 0.028, -0.135, 0.045
    # Drum housing & NOSE UP / NOSE DN indicator plate
    s.tube((-wx, tr_y, tr_z), (tr_x + 0.018, tr_y, tr_z), 0.046, "panel", 14)
    s.quad([(tr_x + 0.019, tr_y - 0.030, tr_z - 0.042), (tr_x + 0.019, tr_y + 0.030, tr_z - 0.042),
            (tr_x + 0.019, tr_y + 0.030, tr_z + 0.042), (tr_x + 0.019, tr_y - 0.030, tr_z + 0.042)],
           "panel", (1, 0, 0), uvs=[within(TEX_TRIMPLATE, 0, 1), within(TEX_TRIMPLATE, 0, 0), within(TEX_TRIMPLATE, 1, 0), within(TEX_TRIMPLATE, 1, 1)])
    # Red trim indicator tab in slotted window above drum
    s.box((tr_x + 0.014, tr_y + 0.036, tr_z - 0.006), (tr_x + 0.026, tr_y + 0.050, tr_z + 0.006), "knob")
    # Rotating crank arm & knurled black crank knob
    crank = Part("trim_crank", (tr_x + 0.020, tr_y, tr_z))
    crank.tube((tr_x + 0.020, tr_y, tr_z), (tr_x + 0.030, tr_y + 0.062, tr_z + 0.016), 0.006, "chrome", 8)
    crank.tube((tr_x + 0.028, tr_y + 0.062, tr_z + 0.016), (tr_x + 0.064, tr_y + 0.062, tr_z + 0.016), 0.012, "black", 10)
    parts.append(crank)

    # Flap lever & 3-notch steel ratchet quadrant (left side near floor/thigh)
    s.box((-wx + 0.032, fl + 0.02, -0.02), (-wx + 0.046, fl + 0.14, 0.24), "metal")
    flap = Part("flap_lever", (-wx + 0.055, fl + 0.07, 0.04))
    flap.tube((-wx + 0.055, fl + 0.07, 0.04), (-wx + 0.055, -0.22, 0.28), 0.009, "chrome", 8)
    flap.tube((-wx + 0.055, -0.22, 0.28), (-wx + 0.055, -0.13, 0.36), 0.015, "rubber", 10)
    flap.tube((-wx + 0.055, -0.13, 0.36), (-wx + 0.055, -0.11, 0.38), 0.007, "chrome", 8)
    parts.append(flap)

    # 4. FRONT & REAR SEATS, SHOULDER HARNESS STRAPS, BUCKLES & HEADREST
    def add_seat(z_back_seat, with_headrest=False):
        # Tubular sage-green seat frame legs
        for side in (-1, 1):
            s.tube((side * 0.21, fl + 0.01, z_back_seat + 0.04), (side * 0.21, -0.38, z_back_seat + 0.04), 0.011, "tube", 8)
            s.tube((side * 0.21, fl + 0.01, z_back_seat + 0.38), (side * 0.21, -0.38, z_back_seat + 0.38), 0.011, "tube", 8)
            s.tube((side * 0.21, -0.38, z_back_seat + 0.02), (side * 0.21, -0.38, z_back_seat + 0.40), 0.011, "tube", 8)
            s.tube((side * 0.21, -0.38, z_back_seat + 0.02), (side * 0.21, 0.16, z_back_seat - 0.04), 0.011, "tube", 8)
        # Tufted heavy bush canvas seat pan cushion with dark leather bolsters
        s.box((-0.205, -0.39, z_back_seat + 0.02), (0.205, -0.30, z_back_seat + 0.40), "seat", uv_area=TEX_CANVAS)
        for side in (-1, 1):
            s.tube((side * 0.205, -0.31, z_back_seat + 0.04), (side * 0.205, -0.31, z_back_seat + 0.38), 0.026, "leather", 8)
        # Contoured seat back
        s.box((-0.205, -0.34, z_back_seat - 0.05), (0.205, 0.16, z_back_seat + 0.03), "seat", uv_area=TEX_CANVAS)
        s.tube((-0.205, 0.16, z_back_seat - 0.01), (0.205, 0.16, z_back_seat - 0.01), 0.024, "leather", 10)
        # Twin shoulder harness webbing straps with brushed steel adjustment buckles
        for side in (-1, 1):
            hx = side * 0.115
            s.box((hx - 0.022, -0.26, z_back_seat + 0.025), (hx + 0.022, 0.175, z_back_seat + 0.042), "webbing")
            s.box((hx - 0.026, 0.01, z_back_seat + 0.036), (hx + 0.026, 0.048, z_back_seat + 0.050), "metal_worn")
            # Strap anchor running back up to overhead carry-through tube + steel mounting bracket
            s.tube((hx, 0.17, z_back_seat - 0.01), (hx * 0.7, 0.565, z_back_seat - 0.20), 0.012, "webbing", 6, flat=0.35)
            s.box((hx * 0.7 - 0.016, 0.556, z_back_seat - 0.215), (hx * 0.7 + 0.016, 0.576, z_back_seat - 0.185), "metal_worn")
        if with_headrest:
            # Sleek low-profile cylindrical leather headrest bolster on twin chrome posts (leaves rear cabin clearly visible!)
            for side in (-1, 1):
                s.tube((side * 0.055, 0.15, z_back_seat - 0.01), (side * 0.055, 0.22, z_back_seat - 0.02), 0.007, "chrome", 8)
            s.tube((-0.088, 0.235, z_back_seat - 0.022), (0.088, 0.235, z_back_seat - 0.022), 0.036, "leather", 12)

    add_seat(-0.30, with_headrest=True)
    add_seat(-1.02, with_headrest=False)

    # 5. BUSH PLANE PROPS: MAP POCKET + FOLDED ALASKA CHART, THERMOS IN BUNGEE CRADLE, REAR BAGGAGE BUNGEES
    # Stitched leather/canvas map pocket on left lower sidewall ahead of throttle
    mp_x = -wx + 0.012
    s.box((-wx, -0.25, 0.42), (mp_x + 0.028, -0.05, 0.64), "leather")
    s.tube((mp_x + 0.028, -0.05, 0.42), (mp_x + 0.028, -0.05, 0.64), 0.009, "leather_dk", 8)
    # Folded Alaska aeronautical sectional chart sticking partway out of the map pocket!
    m_pts = [
        (mp_x + 0.014, -0.07, 0.44),
        (mp_x + 0.014,  0.035, 0.45),
        (mp_x + 0.014,  0.042, 0.62),
        (mp_x + 0.014, -0.07, 0.62),
    ]
    s.quad(m_pts, "white", (1, 0, 0),
           uvs=[within(TEX_MAP, 0, 1), within(TEX_MAP, 0, 0), within(TEX_MAP, 1, 0), within(TEX_MAP, 1, 1)])
    s.quad([(p[0] + 0.007, p[1], p[2]) for p in m_pts], "white", (1, 0, 0),
           uvs=[within(TEX_MAP, 0.1, 1), within(TEX_MAP, 0.1, 0), within(TEX_MAP, 0.95, 0), within(TEX_MAP, 0.95, 1)])
    # Top edge of folded chart paper
    s.quad([m_pts[1], m_pts[2], (m_pts[2][0] + 0.007, m_pts[2][1], m_pts[2][2]), (m_pts[1][0] + 0.007, m_pts[1][1], m_pts[1][2])], "white", (0, 1, 0))

    # Classic Stainless & Red-Enamel Vacuum Thermos strapped in a cradle on the right aft wall (clearly visible!)
    th_x, th_y0, th_z = wx - 0.068, -0.14, -0.60
    # Metal bottom cup cradle bolted to cabin truss
    s.tube((th_x, th_y0 - 0.01, th_z), (th_x, th_y0 + 0.04, th_z), 0.048, "tube_dark", 14)
    # Thermos body (red enamel with stainless ribs + shiny stainless screw-cup lid!)
    th_rings = [
        (th_y0 + 0.00, 0.042), (th_y0 + 0.18, 0.042), (th_y0 + 0.21, 0.036),
        (th_y0 + 0.215, 0.041), (th_y0 + 0.285, 0.040), (th_y0 + 0.292, 0.034),
    ]
    t_loft = [[(th_x + r * math.cos(k / 16 * math.tau), y, th_z + r * math.sin(k / 16 * math.tau)) for k in range(16)] for y, r in th_rings]
    s.loft(t_loft, "thermos_r", uv=lambda i, k: within(TEX_THERMOS, (k % 16) / 16, 1.0 - i / (len(th_rings) - 1)))
    s.lid(t_loft[-1], "chrome", (0, 1, 0))
    # Two taut elastic bungee cords strapping the thermos snugly to the right cabin wall!
    for by in (th_y0 + 0.08, th_y0 + 0.16):
        pts_b = [(wx - 0.014, by, th_z - 0.07), (th_x - 0.045, by, th_z - 0.015), (th_x - 0.045, by, th_z + 0.015), (wx - 0.014, by, th_z + 0.07)]
        s.sweep_path(pts_b, [0.0055] * 4, "bungee_r", sides=6)

    # Rear baggage bay: rolled olive bush tarp + criss-crossed elastic bungee cords anchored strictly
    # inside the solid rear cabin walls (below sill y <= 0.03) and rear bulkhead (z = -1.43) — zero floating hooks!
    s.tube((-0.24, -0.22, -1.28), (0.24, -0.22, -1.28), 0.082, "tarp", 12, uv_area=TEX_CANVAS)
    bungees = [
        ((-wx + 0.022, -0.28, -1.16), (wx - 0.022,  0.02, -1.16), "bungee_r"),
        ((-wx + 0.022,  0.02, -1.16), (wx - 0.022, -0.28, -1.16), "bungee_g"),
        ((-wx + 0.022, -0.13, -1.15), (wx - 0.022, -0.13, -1.15), "bungee_r"),
        ((-0.30, -0.26, -1.43), (0.30, 0.14, -1.43), "bungee_r"),
        ((-0.30,  0.14, -1.43), (0.30, -0.26, -1.43), "bungee_g"),
    ]
    for a, b, col in bungees:
        s.tube(a, b, 0.0065, col, 6)
        s.tube(a, lerp3(a, b, 0.05), 0.0085, "metal_worn", 6)
        s.tube(b, lerp3(b, a, 0.05), 0.0085, "metal_worn", 6)

    # True helical coiled black headset cord plugged into an intercom jack on the left lower post
    s.tube((-wx, 0.02, 0.42), (-wx + 0.026, 0.02, 0.42), 0.007, "chrome", 8)
    cord = [(-wx + 0.030 + 0.007 * math.cos(i * 1.45), 0.015 - i * 0.0065, 0.415 + 0.007 * math.sin(i * 1.45)) for i in range(26)]
    s.sweep_path(cord, [0.0030] * len(cord), "rubber", sides=6)

    return parts


def build_pilot_body_and_hands(s):
    """Seated pilot thighs, knees, lace-up leather boots on the rudder pedals (in `inside`),
    plus sculpted gloved hands and sleeved forearms on the stick (`hand_stick`) and throttle (`hand_throttle`).
    Nothing floats: forearms join smoothly back into the pilot's jacket torso off-screen."""
    fl = FLOOR_Y
    parts = []

    # 1. SEATED PILOT LAP, THIGHS, KNEES & BOOTS (in `inside`, grounded on seat cushion & pedals)
    # Lower torso/jacket waist tucked below the eye so sleeves emerge cleanly from the body
    s.box((-0.18, -0.33, -0.26), (0.18, -0.14, -0.02), "jacket", uv_area=TEX_JACKET)
    for side in (-1, 1):
        # Upper leg / thigh from hip to knee (clear of the central stick!)
        hip = (side * 0.115, -0.28, -0.06)
        knee = (side * 0.148, -0.26, 0.40)
        ankle = (side * 0.135, fl + 0.11, 0.77)
        s.sweep_path([hip, lerp3(hip, knee, 0.5), knee], [0.082, 0.078, 0.068], "trouser", sides=10, uv_area=TEX_TROUSER)
        s.sweep_path([knee, lerp3(knee, ankle, 0.5), ankle], [0.066, 0.056, 0.044], "trouser", sides=10, uv_area=TEX_TROUSER)
        # Lace-up brown leather bush boot resting on rudder pedal
        s.tube(ankle, (side * 0.135, fl + 0.17, 0.85), 0.044, "boot", 10, flat=0.85)
        s.box((side * 0.135 - 0.046, fl + 0.07, 0.77), (side * 0.135 + 0.046, fl + 0.21, 0.88), "boot")
        # Boot sole
        s.box((side * 0.135 - 0.048, fl + 0.06, 0.76), (side * 0.135 + 0.048, fl + 0.21, 0.892), "rubber")

    # 2. RIGHT GLOVED HAND & SLEEVED FOREARM ON FRONT STICK (`hand_stick`)
    # Pivoted at exact same point as `stick`: (0.0, fl + 0.02, 0.36)
    hs = Part("hand_stick", (0.0, fl + 0.02, 0.36))
    # Stick grip sits at (0.0, -0.145..-0.025, 0.302..0.292)
    wrist_r = (0.056, -0.125, 0.255)
    elbow_r = (0.215, -0.235, 0.055)
    shldr_r = (0.210, -0.175, -0.160)
    # Sleeved olive bush-jacket forearm + upper arm ending cleanly INSIDE the glove cuff (zero overlap triangles!)
    cuff_r = lerp3(elbow_r, wrist_r, 0.85)
    hs.sweep_path([shldr_r, elbow_r, lerp3(elbow_r, wrist_r, 0.55), cuff_r, wrist_r],
                  [0.064, 0.056, 0.048, 0.039, 0.032], "jacket", sides=12, uv_area=TEX_JACKET)
    # Leather glove gauntlet wrapping cleanly OUTSIDE the sleeve end
    hs.sweep_path([lerp3(elbow_r, wrist_r, 0.88), wrist_r, (0.032, -0.098, 0.285)],
                  [0.044, 0.038, 0.034], "glove_palm", sides=12)
    # Palm wrapping around the back/right of the stick grip
    hs.sweep_path([(0.036, -0.100, 0.282), (0.024, -0.088, 0.296), (0.014, -0.078, 0.306)],
                  [0.032, 0.034, 0.028], "glove", sides=10)
    # Four curled gloved fingers wrapping firmly around the front of the black rubber stick grip
    for fi, fy in enumerate((-0.054, -0.074, -0.094, -0.114)):
        fz = 0.297 + (fy + 0.084) * 0.08
        f_pts = [
            (0.020, fy, fz - 0.012),
            (0.024, fy, fz + 0.014),
            (0.002, fy, fz + 0.024),
            (-0.022, fy, fz + 0.012),
            (-0.018, fy, fz - 0.006),
        ]
        fr = 0.0096 if fi < 3 else 0.0084
        hs.sweep_path(f_pts, [fr, fr, fr * 0.92, fr * 0.84, fr * 0.72], "glove", sides=8)
    # Thumb wrapping cleanly over the top/left of the stick near the red PTT button
    th_pts = [
        (0.024, -0.070, 0.282),
        (0.010, -0.042, 0.282),
        (-0.010, -0.032, 0.294),
        (-0.018, -0.038, 0.304),
    ]
    hs.sweep_path(th_pts, [0.012, 0.011, 0.010, 0.0085], "glove", sides=8)
    parts.append(hs)

    # 3. LEFT GLOVED HAND & SLEEVED FOREARM ON LEFT-WALL THROTTLE (`hand_throttle`)
    # Throttle grip sits at x = -0.342..-0.292, y = -0.005, z = 0.26 (at mid-throttle 0.5)
    # Pivot matches throttle pivot; dials.rs translates hand_throttle by the exact grip arc!
    ht = Part("hand_throttle", (-WALL_X + 0.026, -0.14, 0.26))
    gx, gy, gz = -WALL_X + 0.056, -0.005, 0.26
    wrist_l = (-0.275, -0.058, 0.195)
    elbow_l = (-0.245, -0.220, 0.015)
    shldr_l = (-0.215, -0.170, -0.165)
    # Sleeved olive bush-jacket forearm + upper arm ending cleanly INSIDE the leather glove gauntlet (zero overlap!)
    cuff_l = lerp3(elbow_l, wrist_l, 0.85)
    ht.sweep_path([shldr_l, elbow_l, lerp3(elbow_l, wrist_l, 0.55), cuff_l, wrist_l],
                  [0.062, 0.054, 0.046, 0.038, 0.031], "jacket", sides=12, uv_area=TEX_JACKET)
    # Leather glove gauntlet wrapping cleanly OUTSIDE the sleeve end
    ht.sweep_path([lerp3(elbow_l, wrist_l, 0.88), wrist_l, (gx + 0.004, gy + 0.010, gz - 0.012)],
                  [0.043, 0.037, 0.032], "glove_palm", sides=12)
    ht.sweep_path([(gx + 0.004, gy + 0.014, gz - 0.014), (gx - 0.006, gy + 0.020, gz + 0.002), (gx - 0.016, gy + 0.018, gz + 0.012)],
                  [0.028, 0.026, 0.022], "glove", sides=8)
    # Curled fingers wrapping over the front of the cylindrical throttle knob
    for fi, dx in enumerate((-0.022, -0.008, 0.006, 0.020)):
        f_pts = [
            (gx + dx, gy + 0.018, gz - 0.006),
            (gx + dx, gy + 0.021, gz + 0.015),
            (gx + dx, gy + 0.002, gz + 0.022),
            (gx + dx, gy - 0.016, gz + 0.010),
        ]
        fr = 0.0088 if fi < 3 else 0.0078
        ht.sweep_path(f_pts, [fr, fr * 0.94, fr * 0.85, fr * 0.72], "glove", sides=7)
    # Thumb pressing against the inboard side of the throttle grip
    ht.sweep_path([(gx + 0.016, gy + 0.006, gz - 0.018), (gx + 0.026, gy - 0.004, gz - 0.002), (gx + 0.020, gy - 0.010, gz + 0.014)],
                  [0.011, 0.010, 0.0085], "glove", sides=7)
    parts.append(ht)

    return parts


def cockpit():
    """Complete, closed, authentic Alaskan bush plane cockpit."""
    s = Part("inside")
    build_shell(s)
    parts = [s]
    parts += build_folding_door()
    parts += build_panel_and_instruments(s)
    parts += build_controls_and_seats(s)
    parts += build_pilot_body_and_hands(s)
    return parts


# =============================================================================
# GLB WRITER (compact i16 pos, i8 normal, u16 uv, u16 indices)
# =============================================================================

def write(name, parts, eye=None, reach=REACH_EXT):
    blob, views, accessors, nodes, meshes = bytearray(), [], [], [], []
    materials = ["plain", "canopy_glass", "tyre", "nozzle_hot"]

    def store(data, **about):
        blob.extend(bytes(-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        accessors.append({"bufferView": len(views) - 1, **about})
        return len(accessors) - 1

    count = 0
    for p in parts:
        at = sub(p.at, eye) if eye else p.at
        node = {"name": p.name, "translation": [round(-at[0], 5), round(at[1], 5), round(at[2], 5)]}
        node["extras"] = {"size": reach}
        if p.axis:
            node["extras"] |= {"axis": [-p.axis[0], p.axis[1], p.axis[2]], "min_deg": p.limits[0], "max_deg": p.limits[1]}
        primitives = []
        for material, (points, _, order) in p.lists.items():
            if not order:
                continue
            assert len(points) < 65535, f"{p.name}/{material} has {len(points)} vertices (>=65535)"
            flip = [k for i in range(0, len(order), 3) for k in (order[i], order[i + 2], order[i + 1])]
            places = [(-q[0], q[1], q[2]) for q, _, _ in points]
            whole = lambda x, most: max(-most, min(most, round(x * most)))
            look = {
                "POSITION": store(b"".join(struct.pack("<3h", *(whole(v / reach, 32767) for v in q)) for q in places), componentType=5122, normalized=True, count=len(points), type="VEC3"),
                "NORMAL": store(b"".join(struct.pack("<3b", whole(-n[0], 127), whole(n[1], 127), whole(n[2], 127)) for _, n, _ in points), componentType=5120, normalized=True, count=len(points), type="VEC3"),
                "TEXCOORD_0": store(b"".join(struct.pack("<2H", *(whole(v, 65535) for v in uv)) for _, _, uv in points), componentType=5123, normalized=True, count=len(points), type="VEC2"),
            }
            primitives.append({"attributes": look, "indices": store(struct.pack(f"<{len(flip)}H", *flip), componentType=5123, count=len(flip), type="SCALAR"), "material": materials.index(material)})
            count += len(flip) // 3
        node["mesh"] = len(meshes)
        meshes.append({"primitives": primitives})
        nodes.append(node)
    if not eye:
        nodes.append({"name": "loc_eye", "translation": [-EYE[0], EYE[1], EYE[2]]})
        for lamp, x in (("red", -5.42), ("green", 5.42)):
            nodes.append({"name": f"loc_light_{lamp}", "translation": [-x, LOW + .17, .05]})
        nodes.append({"name": "loc_light_white", "translation": [0, 1.04, -4.5]})
    blob.extend(bytes(-len(blob) % 4))
    doc = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes, "materials": [{"name": m} for m in materials],
           "buffers": [{"byteLength": len(blob)}], "bufferViews": views, "accessors": accessors}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    out = HERE / name
    out.write_bytes(struct.pack("<3I", 0x46546C67, 2, 28 + len(text) + len(blob)) + struct.pack("<2I", len(text), 0x4E4F534A) + text + struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob))
    print(f"{name}: {count} triangles, {out.stat().st_size:,} bytes")


# =============================================================================
# 2048x2048 PROCEDURAL PBR ATLAS (cub_color.webp + cub_detail.webp)
# =============================================================================

_FONT_CACHE = {}


def load_font(size, mono=False):
    key = (size, mono)
    if key in _FONT_CACHE:
        return _FONT_CACHE[key]
    paths = (
        ["/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]
        if mono else
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
    )
    for p in paths:
        if Path(p).exists():
            f = ImageFont.truetype(p, size)
            _FONT_CACHE[key] = f
            return f
    return ImageFont.load_default()


def draw_dial(draw, glow_draw, name):
    """High-resolution 248x248 dial face + matching glow/AO mask for dusk/night warm illumination."""
    x, y, w, h = DIALS[name]
    cx, cy, r = x + w / 2, y + h / 2, w / 2
    # Slightly off-black vintage matte face (never pure black!)
    draw.rectangle((x - 4, y - 4, x + w + 4, y + h + 4), fill=(18, 20, 21, 168))
    # Very low background AO for dial face so night glow lights markings & scales softly without washing out!
    glow_draw.rectangle((x - 4, y - 4, x + w + 4, y + h + 4), fill=(128, 128, 18, 0))
    # Subtle radial vignette inside dial face
    draw.ellipse((x + 6, y + 6, x + w - 6, y + h - 6), fill=(22, 24, 26, 160))
    white = (232, 228, 212, 168)
    cream = (224, 212, 178, 168)
    green = (58, 148, 68, 168)
    yellow = (214, 174, 42, 168)
    red = (204, 44, 34, 168)
    glow_hi = (128, 128, 248, 0)
    glow_md = (128, 128, 196, 0)

    def put(angle, a, b, wide, ink=white):
        s, c = math.sin(math.radians(angle)), -math.cos(math.radians(angle))
        pts = (cx + a * r * s, cy + a * r * c, cx + b * r * s, cy + b * r * c)
        draw.line(pts, fill=ink, width=wide)
        glow_draw.line(pts, fill=glow_hi, width=wide + 1)

    def word(angle, out, text, size=28, ink=white, mono=False):
        s, c = math.sin(math.radians(angle)), -math.cos(math.radians(angle))
        f = load_font(size, mono=mono)
        draw.text((cx + out * r * s, cy + out * r * c), text, font=f, fill=ink, anchor="mm")
        glow_draw.text((cx + out * r * s, cy + out * r * c), text, font=f, fill=glow_hi, anchor="mm")

    def arc(a, b, out, ink, wide=8):
        box = (cx - out * r, cy - out * r, cx + out * r, cy + out * r)
        draw.arc(box, a - 90, b - 90, fill=ink, width=wide)
        glow_draw.arc(box, a - 90, b - 90, fill=glow_md, width=wide)

    if name == "speed":
        at = lambda mph: 2.0 * (mph - 20)
        arc(at(43), at(85), 0.96, white, 7)
        arc(at(47), at(121), 0.88, green, 9)
        arc(at(121), at(153), 0.88, yellow, 9)
        put(at(153), 0.74, 0.98, 7, red)
        for mph in range(30, 161, 5):
            if mph % 20 == 0:
                put(at(mph), 0.72, 0.94, 4)
                word(at(mph), 0.56 if mph < 100 else 0.60, str(mph), 26 if mph < 100 else 19)
            elif mph % 10 == 0:
                put(at(mph), 0.78, 0.94, 3)
            else:
                put(at(mph), 0.85, 0.94, 2)
        word(0, 0.25, "AIRSPEED", 15, cream)
        word(180, 0.30, "MPH", 18, cream)
    elif name == "height":
        for k in range(50):
            put(k * 7.2, 0.77 if k % 5 == 0 else 0.86, 0.96, 4 if k % 5 == 0 else 2)
        for k in range(10):
            word(k * 36, 0.62, str(k), 30)
        # Kollsman barometric window artwork
        draw.rectangle((cx + 26, cy - 14, cx + 82, cy + 14), fill=(12, 14, 15, 168), outline=(120, 120, 114, 168), width=2)
        draw.text((cx + 54, cy), "29.92", font=load_font(15, mono=True), fill=cream, anchor="mm")
        glow_draw.text((cx + 54, cy), "29.92", font=load_font(15, mono=True), fill=glow_md, anchor="mm")
        word(0, 0.28, "ALT", 18, cream)
        word(180, 0.32, "100 FT", 15, cream)
    elif name == "rpm":
        at = lambda n: -135 + n / 3000 * 270
        arc(at(1800), at(2700), 0.91, green, 9)
        put(at(2700), 0.74, 0.98, 7, red)
        for n in range(0, 3001, 100):
            put(at(n), 0.75 if n % 500 == 0 else 0.84, 0.95, 4 if n % 500 == 0 else 2)
        for n in range(0, 31, 5):
            word(at(n * 100), 0.56, str(n), 27)
        # Recording tach hours drum
        draw.rectangle((cx - 42, cy + 28, cx + 42, cy + 54), fill=(12, 13, 14, 168), outline=(110, 110, 104, 168), width=2)
        draw.text((cx, cy + 41), "0482.6", font=load_font(16, mono=True), fill=cream, anchor="mm")
        word(0, 0.28, "RPM x100", 15, cream)
    elif name == "climb":
        for v in range(-15, 16, 1):
            ang = -90 + v * 10
            if v % 5 == 0:
                put(ang, 0.73, 0.95, 4)
                word(ang, 0.55, str(abs(v)), 26)
            else:
                put(ang, 0.84, 0.95, 2)
        word(-45, 0.30, "UP", 15, cream)
        word(-135, 0.30, "DN", 15, cream)
        word(90, 0.34, "FT/MIN", 14, cream)
        word(90, 0.54, "x100", 13, cream)
    elif name == "oil":
        arc(-55, 65, 0.90, green, 10)
        arc(-115, -55, 0.90, yellow, 8)
        put(-118, 0.74, 0.96, 6, red)
        put(95, 0.74, 0.96, 6, red)
        for a in range(-120, 121, 30):
            put(a, 0.74, 0.95, 3)
        for a, lbl in ((-120, "0"), (-60, "30"), (0, "60"), (60, "90"), (120, "120")):
            word(a, 0.56, lbl, 20)
        word(180, 0.32, "OIL PSI", 18, cream)
    elif name == "slip":
        # Classic curved inclinometer spirit tube + turn ticks
        draw.rounded_rectangle((x + 18, y + h * 0.44, x + w - 18, y + h * 0.74), 28, fill=(198, 200, 174, 96), outline=(50, 52, 48, 168), width=3)
        glow_draw.rounded_rectangle((x + 20, y + h * 0.46, x + w - 20, y + h * 0.72), 26, fill=glow_md)
        for k in (-1, 1):
            draw.line((cx + k * 24, y + h * 0.44, cx + k * 24, y + h * 0.74), fill=(24, 24, 26, 140), width=5)
        for a in (-30, -15, 0, 15, 30):
            put(a, 0.74, 0.92, 4)
        word(0, 0.48, "SLIP", 22, cream)
        word(180, 0.66, "TURN & BANK", 14, cream)
    elif name == "fuel":
        arc(-120, -68, 0.90, red, 10)
        arc(-68, 120, 0.90, green, 9)
        for frac, lbl in ((0.0, "E"), (0.25, "1/4"), (0.5, "1/2"), (0.75, "3/4"), (1.0, "F")):
            a = -120 + frac * 240
            put(a, 0.72, 0.95, 4, red if frac == 0.0 else white)
            word(a, 0.54, lbl, 22 if len(lbl) == 1 else 18, red if frac == 0.0 else white)
        for k in range(1, 16):
            if k % 4 != 0:
                put(-120 + k * 15, 0.84, 0.95, 2)
        word(180, 0.34, "FUEL", 20, cream)
        word(180, 0.55, "GAL", 15, cream)
    elif name == "compass":
        # Cylindrical drum strip: -180..+180 deg across x..x+w so N (0 deg) sits dead centre at u = 0.5!
        draw.rectangle((x, y, x + w, y + h), fill=(18, 20, 22, 160))
        glow_draw.rectangle((x, y, x + w, y + h), fill=(128, 128, 18, 0))
        labels = ["N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33"]
        for deg_i in range(0, 360, 10):
            # Map heading 0 deg -> u = 0.5, +90 (E) -> u = 0.75, 270 (W) -> u = 0.25
            u = ((deg_i + 180) % 360) / 360.0
            px = x + u * w
            major = (deg_i % 30 == 0)
            y0 = y + h * (0.24 if major else 0.34)
            y1 = y + h * 0.48
            draw.line((px, y0, px, y1), fill=white, width=3 if major else 2)
            glow_draw.line((px, y0, px, y1), fill=glow_hi, width=3 if major else 2)
            if major:
                lbl = labels[deg_i // 30]
                col = (224, 176, 54, 168) if lbl in ("N", "E", "S", "W") else white
                f = load_font(22 if len(lbl) == 1 else 18)
                draw.text((px, cy + 26), lbl, font=f, fill=col, anchor="mm")
                glow_draw.text((px, cy + 26), lbl, font=f, fill=glow_hi, anchor="mm")


def height_to_normal(h_map, strength=2.2):
    """Convert a 2D float height array (0..1) into tangent-space (nx, ny) uint8 channels."""
    gx = np.gradient(h_map, axis=1) * strength
    gy = np.gradient(h_map, axis=0) * strength
    nx = np.clip(np.round(128.0 - gx * 127.0), 4, 251).astype(np.uint8)
    ny = np.clip(np.round(128.0 + gy * 127.0), 4, 251).astype(np.uint8)
    return nx, ny


def fill_pbr_textures(color_arr, detail_arr):
    """Synthesise rich procedural PBR tiles directly into the 2048x2048 color & detail numpy arrays."""
    rng = np.random.default_rng(18)

    def put_tile(area, rgb, rough, h_map, ao=None, metal=None, norm_str=3.0):
        x, y, w, h = area
        color_arr[y:y + h, x:x + w, :3] = np.clip(rgb, 0, 255).astype(np.uint8)
        color_arr[y:y + h, x:x + w, 3] = np.clip(rough, 16, 250).astype(np.uint8)
        nx, ny = height_to_normal(h_map, norm_str)
        detail_arr[y:y + h, x:x + w, 0] = nx
        detail_arr[y:y + h, x:x + w, 1] = ny
        detail_arr[y:y + h, x:x + w, 2] = 242 if ao is None else np.clip(ao, 40, 255).astype(np.uint8)
        detail_arr[y:y + h, x:x + w, 3] = 0 if metal is None else np.clip(metal, 0, 255).astype(np.uint8)

    # 1. CRACKLE-PAINT CHARCOAL ALUMINIUM (instrument panel & boot cowl)
    x, y, w, h = TEX_CRACKLE
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    coarse = rng.normal(0, 1, (h // 4, w // 4)).astype(np.float32)
    coarse = np.asarray(Image.fromarray(coarse).resize((w, h), Image.Resampling.BICUBIC))
    fine = rng.normal(0, 1, (h // 2, w // 2)).astype(np.float32)
    fine = np.asarray(Image.fromarray(fine).resize((w, h), Image.Resampling.BILINEAR))
    pebble = 0.60 * coarse + 0.40 * fine
    crackle_h = 0.5 + 0.16 * pebble
    # Subtle edge wear / bright metal scratches near top/bottom borders
    edge_wear = np.clip(1.0 - np.minimum(yy, h - 1 - yy) / 10.0, 0.0, 1.0) * np.clip(coarse * 0.6 + 0.5, 0.0, 1.0)
    base_rgb = np.stack([36 + 7 * pebble, 38 + 7 * pebble, 40 + 7 * pebble], axis=-1)
    rgb = base_rgb * (1 - 0.6 * edge_wear[..., None]) + np.array([172, 176, 178]) * (0.6 * edge_wear[..., None])
    rough = 176 + 18 * pebble - 90 * edge_wear
    ao = 236 + 14 * pebble
    metal = 18 + 200 * edge_wear
    put_tile(TEX_CRACKLE, rgb, rough, crackle_h, ao=ao, metal=metal, norm_str=4.2)

    # 2. VARNISHED SITKA-SPRUCE / BIRCH WOOD (lower switch fascia & baggage shelf)
    x, y, w, h = TEX_WOOD
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    warp = np.asarray(Image.fromarray(rng.normal(0, 1, (h // 16, w // 16)).astype(np.float32)).resize((w, h), Image.Resampling.BICUBIC))
    grain = np.sin(yy * 0.24 + warp * 4.5 + np.sin(xx * 0.025) * 3.0) * 0.5 + 0.5
    fine_g = np.sin(yy * 0.95 + warp * 8.0) * 0.25 + 0.25
    g = 0.7 * grain + 0.3 * fine_g
    rgb = np.stack([112 + 52 * g, 68 + 38 * g, 34 + 20 * g], axis=-1)
    rough = 84 + 22 * (1.0 - g)
    put_tile(TEX_WOOD, rgb, rough, g * 0.35, ao=238 + 12 * g, norm_str=2.2)

    # 3. LACED DOPED-FABRIC INTERIOR LINING (canvas weave + stitched rib bands + lacing eyelets)
    x, y, w, h = TEX_CLOTH
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    weave = (np.sin(xx * 1.4) * np.sin(yy * 1.4)) * 0.14
    rib_tape = np.exp(-((xx % 128 - 64) / 7.0) ** 2)
    stitch = rib_tape * (np.sin(yy * 0.55) > 0.45).astype(np.float32)
    sag = np.sin((xx % 128) / 128.0 * np.pi) * 0.16
    cloth_h = 0.5 + weave + 0.18 * rib_tape + 0.10 * stitch + sag
    shade = 1.0 - 0.07 * (1.0 - sag / 0.16) - 0.08 * rib_tape + 0.04 * weave
    rgb = np.stack([192 * shade, 182 * shade, 158 * shade], axis=-1)
    # Dark edge lacing band along bottom/top edges
    lace_band = (yy < 18) | (yy > h - 18)
    rgb[lace_band] = rgb[lace_band] * 0.84
    # Lacing eyelets & diagonal lacing cord along top & bottom edges
    for ey in (10, h - 10):
        for ex in range(16, w, 32):
            d2 = (xx - ex) ** 2 + (yy - ey) ** 2
            rgb[d2 < 16] = [140, 134, 118]
            rgb[d2 < 5] = [48, 44, 38]
    rough = 216 + 14 * weave
    ao = 236 + 16 * sag - 24 * rib_tape
    put_tile(TEX_CLOTH, rgb, rough, cloth_h, ao=ao, norm_str=3.0)

    # 4. STITCHED FINE-GRAIN LEATHER (glare shield & stick boots — subtle pebble, crisp front stitching)
    x, y, w, h = TEX_LEATHER
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    p1 = np.asarray(Image.fromarray(rng.normal(0, 1, (h // 6, w // 6)).astype(np.float32)).resize((w, h), Image.Resampling.BICUBIC))
    p2 = np.asarray(Image.fromarray(rng.normal(0, 0.4, (h // 2, w // 2)).astype(np.float32)).resize((w, h), Image.Resampling.BILINEAR))
    peb = np.clip(0.5 + 0.14 * p1 + 0.08 * p2, 0.0, 1.0)
    rgb = np.stack([38 + 12 * peb, 32 + 10 * peb, 28 + 8 * peb], axis=-1)
    # Fine saddle-stitching line along front edge of glare shield
    seam = (np.abs(yy - 18) < 1.8)
    dash = ((xx % 18) < 9)
    st = seam & dash
    rgb[st] = [148, 126, 94]
    peb[st] += 0.18
    rough = 172 + 26 * (1.0 - peb)
    put_tile(TEX_LEATHER, rgb, rough, peb, ao=232 + 18 * peb, norm_str=1.9)

    # 4b. DARK BUSH TROUSER CANVAS / DENIM TWILL (clean diagonal twill, no horizontal seat-quilt stripes!)
    x, y, w, h = TEX_TROUSER
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    tw = np.sin((xx + yy) * 1.15) * 0.12 + np.sin(xx * 0.06 + yy * 0.03) * 0.16
    rgb = np.stack([52 + 10 * tw, 58 + 11 * tw, 68 + 12 * tw], axis=-1)
    put_tile(TEX_TROUSER, rgb, 232 + 8 * tw, 0.5 + 0.16 * tw, ao=230 + 18 * tw, norm_str=1.8)

    # 5. FLOORBOARD & METAL SCUFF / GRAVEL DUST
    x, y, w, h = TEX_FLOOR
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    grit = np.asarray(Image.fromarray(rng.normal(0, 1, (h // 4, w // 4)).astype(np.float32)).resize((w, h), Image.Resampling.BICUBIC))
    wood_f = np.sin(xx * 0.22 + grit * 2.5) * 0.5 + 0.5
    plank = (np.abs(xx % 96 - 1.5) < 1.8).astype(np.float32)
    rgb = np.stack([68 + 18 * wood_f - 28 * plank + 10 * grit,
                    64 + 16 * wood_f - 26 * plank + 9 * grit,
                    54 + 13 * wood_f - 22 * plank + 8 * grit], axis=-1)
    rough = 200 + 22 * grit
    put_tile(TEX_FLOOR, rgb, rough, 0.4 * wood_f - 0.35 * plank + 0.1 * grit, ao=238 - 65 * plank, norm_str=3.0)

    # 6. HEAVY TUFTED BUSH CANVAS (seats & trousers)
    x, y, w, h = TEX_CANVAS
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    twill = np.sin((xx + yy) * 1.1) * 0.15 + np.sin((xx - yy) * 0.9) * 0.10
    quilt = np.exp(-((yy % 64 - 32) / 3.5) ** 2)
    puff = np.sin((yy % 64) / 64.0 * np.pi)
    rgb = np.stack([88 + 14 * puff - 24 * quilt + 8 * twill,
                    76 + 12 * puff - 20 * quilt + 7 * twill,
                    58 + 10 * puff - 16 * quilt + 6 * twill], axis=-1)
    rough = 224 + 12 * twill
    put_tile(TEX_CANVAS, rgb, rough, 0.5 + 0.28 * puff - 0.30 * quilt + 0.12 * twill, ao=224 + 26 * puff - 55 * quilt, norm_str=3.6)

    # 7. OLIVE BUSH JACKET SLEEVE TWILL
    x, y, w, h = TEX_JACKET
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    fold = np.sin(yy * 0.08 + np.sin(xx * 0.06) * 1.5) * 0.5 + 0.5
    tw = np.sin((xx + yy) * 1.3) * 0.15
    rgb = np.stack([56 + 16 * fold + 6 * tw, 68 + 18 * fold + 7 * tw, 52 + 14 * fold + 6 * tw], axis=-1)
    put_tile(TEX_JACKET, rgb, 224 + 10 * tw, 0.4 * fold + 0.12 * tw, ao=220 + 28 * fold, norm_str=2.6)

    # 8. THERMOS (red enamel body + ribbed stainless bands + shiny stainless cup lid)
    x, y, w, h = TEX_THERMOS
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    v = yy / h  # 0 top (cup lid) .. 1 bottom
    rgb = np.zeros((h, w, 3), np.float32)
    rough = np.full((h, w), 62.0, np.float32)
    metal = np.full((h, w), 36.0, np.float32)
    hm = np.full((h, w), 0.5, np.float32)
    # Red enamel body
    rgb[:] = [152, 32, 26]
    # Ribbed horizontal rings on body
    ribs = np.sin(yy * 0.55) * 0.5 + 0.5
    body_rib = (v > 0.34) & (v < 0.88)
    hm[body_rib] = 0.4 + 0.25 * ribs[body_rib]
    rgb[body_rib] *= (0.90 + 0.14 * ribs[body_rib, None])
    # Top stainless cup lid (v < 0.28) + neck ring + bottom steel band (v > 0.90)
    steel = (v < 0.28) | ((v > 0.29) & (v < 0.34)) | (v > 0.90)
    brush = np.sin(xx * 0.8) * 6.0
    rgb[steel] = np.clip(np.stack([192 + brush, 196 + brush, 198 + brush], axis=-1)[steel], 0, 255)
    rough[steel] = 52.0
    metal[steel] = 232.0
    put_tile(TEX_THERMOS, rgb, rough, hm, ao=242, metal=metal, norm_str=3.0)


def draw_props_and_placards(picture, detail_img):
    """Draw the folded Alaska sectional chart, VHF radio faceplate, switch placards,
    throttle/trim/compass plates, and PA-18 data plate onto the 2048x2048 atlas."""
    draw = ImageDraw.Draw(picture)
    glow = ImageDraw.Draw(detail_img)

    # 1. ALASKA SECTIONAL CHART (TEX_MAP: braided Knik River, blue water, green/tan terrain, magenta airways)
    x, y, w, h = TEX_MAP
    draw.rectangle((x, y, x + w, y + h), fill=(216, 212, 186, 206))
    # Green valley & tan mountain relief blobs
    draw.polygon([(x, y + 80), (x + 160, y + 40), (x + 310, y + 110), (x + w, y + 70), (x + w, y + h), (x, y + h)], fill=(182, 202, 166, 206))
    draw.polygon([(x + 180, y + 180), (x + w, y + 140), (x + w, y + h), (x + 130, y + h)], fill=(196, 178, 146, 206))
    # Braided glacial Knik River / Turnagain Arm in aviation chart blue
    for off, lw in ((0, 22), (18, 10), (-14, 9)):
        pts = [(x, y + 290 + off), (x + 90, y + 240 + off), (x + 200, y + 200 + off), (x + 310, y + 150 + off), (x + w, y + 110 + off)]
        draw.line(pts, fill=(104, 158, 198, 206), width=lw)
    # Magenta VFR airway lines, compass rose & airport symbol
    mag = (168, 56, 126, 206)
    draw.line((x + 30, y + 40, x + 340, y + 320), fill=mag, width=4)
    draw.line((x + 40, y + 340, x + 320, y + 50), fill=mag, width=3)
    draw.ellipse((x + 140, y + 120, x + 230, y + 210), outline=mag, width=4)
    draw.ellipse((x + 74, y + 248, x + 98, y + 272), outline=(44, 72, 148, 206), width=4)
    draw.text((x + 186, y + 62), "KNIK RIVER", font=load_font(22), fill=(36, 48, 72, 206), anchor="mm")
    draw.text((x + 110, y + 294), "PALMER 249", font=load_font(18), fill=(44, 62, 118, 206), anchor="mm")
    draw.text((x + 286, y + 258), "6240", font=load_font(20), fill=(92, 62, 42, 206), anchor="mm")
    # Paper fold crease lines
    for cx_f in (x + w // 2, x + w // 4):
        draw.line((cx_f, y, cx_f, y + h), fill=(154, 148, 128, 206), width=3)
    draw.line((x, y + h // 2, x + w, y + h // 2), fill=(154, 148, 128, 206), width=3)

    # 2. VHF COMM RADIO FACEPLATE (TEX_RADIO, digits glow amber at dusk/night via nozzle_hot while body stays dark!)
    x, y, w, h = TEX_RADIO
    draw.rectangle((x, y, x + w, y + h), fill=(24, 26, 28, 168))
    glow.rectangle((x, y, x + w, y + h), fill=(128, 128, 8, 0))
    draw.rectangle((x + 14, y + 14, x + w - 14, y + 96), fill=(12, 16, 14, 150), outline=(92, 96, 98, 168), width=3)
    # Frequency digits
    amber = (242, 168, 56, 168)
    dim_a = (182, 126, 48, 168)
    draw.text((x + 106, y + 54), "122.90", font=load_font(38, mono=True), fill=amber, anchor="mm")
    draw.text((x + 278, y + 54), "121.50", font=load_font(34, mono=True), fill=dim_a, anchor="mm")
    glow.text((x + 106, y + 54), "122.90", font=load_font(38, mono=True), fill=(128, 128, 255, 0), anchor="mm")
    glow.text((x + 278, y + 54), "121.50", font=load_font(34, mono=True), fill=(128, 128, 192, 0), anchor="mm")
    draw.text((x + 106, y + 116), "USE   VHF COM", font=load_font(18), fill=(214, 212, 200, 168), anchor="mm")
    draw.text((x + 278, y + 116), "STBY", font=load_font(18), fill=(184, 182, 170, 168), anchor="mm")

    # 3. WIDE PROPORTIONAL SWITCH PLACARD STRIP (TEX_PLACARD: 1024x96, mapped across x = -0.34..+0.06)
    x, y, w, h = TEX_PLACARD
    draw.rectangle((x, y, x + w, y + h), fill=(26, 28, 30, 160), outline=(176, 178, 174, 160), width=4)
    # Exact pixel positions matching switch X coords in [-0.34, +0.06] (span 0.40 m -> 1024 px = 2560 px/m)
    px_of = lambda sx: x + int((sx - (-0.34)) / 0.40 * w)
    for sx, txt in ((-0.320, "IGN"), (-0.268, "MSTR"), (-0.232, "MAG L"), (-0.196, "MAG R"), (-0.160, "NAV"), (-0.124, "LAND"), (-0.015, "CIRCUIT BREAKERS")):
        draw.text((px_of(sx), y + h // 2), txt, font=load_font(22 if len(txt) <= 5 else 24), fill=(236, 234, 222, 160), anchor="mm")
    for sx_div in (-0.294, -0.250, -0.214, -0.178, -0.142, -0.100):
        dx = px_of(sx_div)
        draw.line((dx, y + 12, dx, y + h - 12), fill=(112, 114, 110, 160), width=2)
    x, y, w, h = TEX_KNOBPLATE
    draw.rectangle((x, y, x + w, y + h), fill=(26, 28, 30, 160), outline=(176, 178, 174, 160), width=4)
    px_k = lambda kx: x + int((kx - 0.08) / 0.20 * w)
    for kx, txt in ((0.115, "MIXTURE"), (0.175, "CARB HT"), (0.240, "PRIMER")):
        draw.text((px_k(kx), y + h // 2), txt, font=load_font(24), fill=(236, 234, 222, 160), anchor="mm")

    # 4. PA-18 DATA PLATE (TEX_DATAPLATE)
    x, y, w, h = TEX_DATAPLATE
    draw.rectangle((x, y, x + w, y + h), fill=(28, 30, 32, 140), outline=(194, 196, 192, 140), width=5)
    draw.text((x + w // 2, y + 36), "PA-18  ·  MAX 1750 LB", font=load_font(32), fill=(232, 230, 220, 140), anchor="mm")
    draw.text((x + w // 2, y + 86), "VNE 153  ·  FLAPS 85  ·  SOLO FRONT", font=load_font(22), fill=(214, 186, 98, 140), anchor="mm")

    # 5. THROTTLE QUADRANT PLACARD (TEX_QUADPLATE)
    x, y, w, h = TEX_QUADPLATE
    draw.rectangle((x, y, x + w, y + h), fill=(32, 34, 36, 152), outline=(182, 186, 188, 152), width=5)
    draw.text((x + 90, y + 40), "CLOSE", font=load_font(28), fill=(230, 228, 218, 152), anchor="mm")
    draw.text((x + w // 2, y + 90), "THROTTLE", font=load_font(26), fill=(224, 186, 92, 152), anchor="mm")
    draw.text((x + w - 90, y + 40), "OPEN", font=load_font(28), fill=(230, 228, 218, 152), anchor="mm")
    draw.line((x + 150, y + 40, x + w - 150, y + 40), fill=(230, 228, 218, 152), width=4)

    # 6. TRIM CRANK PLACARD (TEX_TRIMPLATE)
    x, y, w, h = TEX_TRIMPLATE
    draw.rectangle((x, y, x + w, y + h), fill=(32, 34, 36, 152), outline=(182, 186, 188, 152), width=5)
    draw.text((x + w // 2, y + 36), "ELEVATOR TRIM", font=load_font(28), fill=(230, 228, 218, 152), anchor="mm")
    draw.text((x + 115, y + 88), "NOSE UP", font=load_font(24), fill=(224, 186, 92, 152), anchor="mm")
    draw.text((x + w - 120, y + 88), "NOSE DN", font=load_font(24), fill=(224, 186, 92, 152), anchor="mm")

    # 7. COMPASS DEVIATION CARD (TEX_COMPCARD)
    x, y, w, h = TEX_COMPCARD
    draw.rectangle((x, y, x + w, y + h), fill=(226, 220, 198, 184), outline=(32, 34, 36, 184), width=5)
    draw.text((x + w // 2, y + 34), "FOR    N    E    S    W", font=load_font(28, mono=True), fill=(28, 30, 32, 184), anchor="mm")
    draw.text((x + w // 2, y + 86), "STEER 001  089  181  269", font=load_font(28, mono=True), fill=(28, 30, 32, 184), anchor="mm")


def paint():
    random.seed(4)
    picture = Image.new("RGBA", (SIZE, SIZE), (60, 60, 60, 160))
    detail_img = Image.new("RGBA", (SIZE, SIZE), (128, 128, 246, 0))
    draw = ImageDraw.Draw(picture)
    glow_draw = ImageDraw.Draw(detail_img)

    # 1. Exterior wings & fuselage at crisp 2x resolution
    red = PALETTE["red"][:4]
    cream = PALETTE["cream"][:4]
    for area, base in ((TOP, cream), (UNDER, tuple(int(c * 0.93) for c in cream[:3]) + (92,))):
        x, y, w, h = area
        draw.rectangle((x, y, x + w, y + h), fill=base)
        for k in range(19):
            at = x + (k + 0.5) / 18 * w
            draw.line((at, y, at, y + h), fill=tuple(int(c * 0.90) for c in base[:3]) + (96,), width=6)
            draw.line((at + 6, y, at + 6, y + h), fill=tuple(min(int(c * 1.04), 255) for c in base[:3]) + (82,), width=3)
        for share in (0.12, 0.55, 0.745):
            draw.line((x, y + share * h, x + w, y + share * h), fill=tuple(int(c * 0.86) for c in base[:3]) + (96,), width=4)
        draw.rectangle((x, y, x + w, y + h * 0.055), fill=red)
        draw.rectangle((x + w * 0.90, y, x + w, y + h), fill=red)
        if area is TOP:
            draw.rectangle((x + w * 0.87, y, x + w * 0.885, y + h), fill=red)

    x, y, w, h = SIDE
    draw.rectangle((x, y, x + w, y + h), fill=red)
    line = lambda u: y + h * (0.60 - 0.13 * u ** 1.5 + 0.10 * max(0, 0.25 - u))
    points = [(x + u / 60 * w, line(u / 60)) for u in range(61)]
    draw.polygon(points + [(x + w, y + h), (x, y + h)], fill=cream)
    draw.line([(a, b + 14) for a, b in points], fill=red, width=6)
    for u in (0.129, 0.20, 0.355, 0.50):
        draw.line((x + u * w, y, x + u * w, y + h), fill=(90, 40, 32, 100), width=3)
    dirt = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    on = ImageDraw.Draw(dirt)
    for _ in range(520):
        a, b = x + random.random() ** 0.7 * w, y + h * (1 - 0.38 * random.random() ** 2)
        r = random.uniform(2, 12)
        on.ellipse((a - 2.2 * r, b - r * 0.6, a + 2.2 * r, b + r * 0.6), fill=(92, 88, 78, random.randint(12, 38)))
    for _ in range(70):
        a, b = x + random.uniform(0.10, 0.22) * w, y + h * random.uniform(0.82, 1.0)
        on.line((a, b, a + random.uniform(80, 380), b + random.uniform(-3, 4)), fill=(48, 42, 36, 26), width=random.randint(2, 6))
    rough = picture.getchannel("A")
    picture = Image.alpha_composite(picture.convert("RGB").convert("RGBA"), dirt)
    picture.putalpha(rough)

    # 2. Procedural PBR tiles (NumPy)
    color_arr = np.asarray(picture).copy()
    detail_arr = np.asarray(detail_img).copy()
    fill_pbr_textures(color_arr, detail_arr)

    # 3. Palette swatches (with distinct roughness, metallic & AO!)
    for i, name in enumerate(NAMES):
        col, row = i % 32, i // 32
        ax, ay = col * CELL, SIZE - CELL * (2 + row)
        r, g, b, rg, mt, ao = PALETTE[name]
        color_arr[ay:ay + CELL, ax:ax + CELL] = [r, g, b, rg]
        detail_arr[ay:ay + CELL, ax:ax + CELL] = [128, 128, ao, mt]

    picture = Image.fromarray(color_arr, "RGBA")
    detail_img = Image.fromarray(detail_arr, "RGBA")
    draw = ImageDraw.Draw(picture)
    glow_draw = ImageDraw.Draw(detail_img)

    # 4. Crisp 248x248 instrument dial faces + night glow masks
    for name in DIAL_NAMES:
        draw_dial(draw, glow_draw, name)

    # 5. Alaska map, VHF radio, placards & data plates
    draw_props_and_placards(picture, detail_img)

    # Quantize roughness (alpha) to step 8 as in pack.py for tiny WebP size with zero visible loss
    c_final = np.asarray(picture).copy()
    c_final[..., 3] = np.clip((c_final[..., 3].astype(int) + 4) // 8 * 8, 0, 255)
    Image.fromarray(c_final, "RGBA").save(HERE / "cub_color.webp", "WEBP", quality=92, method=6, alpha_quality=100, exact=True)

    # Quantize detail slightly for compact lossless WebP (smooth normals step 8, clean AO/metal)
    d_final = np.asarray(detail_img).copy()
    d_final[..., 0] = np.clip((d_final[..., 0].astype(int) + 4) // 8 * 8, 8, 248)
    d_final[..., 1] = np.clip((d_final[..., 1].astype(int) + 4) // 8 * 8, 8, 248)
    d_final[..., 2] = np.clip((d_final[..., 2].astype(int) + 4) // 8 * 8, 0, 255)
    d_final[..., 3] = np.clip((d_final[..., 3].astype(int) + 8) // 16 * 16, 0, 255)
    Image.fromarray(d_final, "RGBA").save(HERE / "cub_detail.webp", "WEBP", lossless=True, exact=True, method=6)

    for name in ("cub_color.webp", "cub_detail.webp"):
        print(f"{name}: {(HERE / name).stat().st_size:,} bytes")


# =============================================================================
# AUTOMATED 2,000-RAY CLOSED-SHELL & FRONT-FACE VERIFICATION
# =============================================================================

def verify_closed_shell(parts, eye=EYE, n_rays=2000):
    """Cast `n_rays` uniform Fibonacci-sphere rays from `eye` against all triangles in `parts`.
    Every ray must hit a front-facing triangle (solid or glass), never empty air and never a back-face."""
    tris_v0, tris_v1, tris_v2, tris_mat = [], [], [], []
    for p in parts:
        for mat, (pts, _, order) in p.lists.items():
            world_pts = [add(q, p.at) for q, _, _ in pts]
            for i in range(0, len(order), 3):
                tris_v0.append(world_pts[order[i]])
                tris_v1.append(world_pts[order[i + 1]])
                tris_v2.append(world_pts[order[i + 2]])
                tris_mat.append(1 if mat == "canopy_glass" else 0)
    v0 = np.array(tris_v0, dtype=np.float64)
    v1 = np.array(tris_v1, dtype=np.float64)
    v2 = np.array(tris_v2, dtype=np.float64)
    mats = np.array(tris_mat, dtype=np.int32)
    e1 = v1 - v0
    e2 = v2 - v0
    fn = np.cross(e1, e2)
    fn_norm = np.linalg.norm(fn, axis=1, keepdims=True)
    fn = fn / np.maximum(fn_norm, 1e-12)

    origin = np.array(eye, dtype=np.float64)
    s_vec = origin[None, :] - v0
    golden = math.pi * (3.0 - math.sqrt(5.0))

    misses = []
    backfaces = []
    solid_hits = 0
    glass_hits = 0

    for k in range(n_rays):
        y = 1.0 - 2.0 * (k + 0.5) / n_rays
        rad = math.sqrt(max(0.0, 1.0 - y * y))
        theta = golden * k
        d = np.array([math.cos(theta) * rad, y, math.sin(theta) * rad], dtype=np.float64)
        h = np.cross(d, e2)
        det = np.einsum("ij,ij->i", e1, h)
        valid = np.abs(det) > 1e-11
        inv_det = np.where(valid, 1.0 / np.where(valid, det, 1.0), 0.0)
        u = np.einsum("ij,ij->i", s_vec, h) * inv_det
        q = np.cross(s_vec, e1)
        v = np.einsum("j,ij->i", d, q) * inv_det
        t = np.einsum("ij,ij->i", e2, q) * inv_det
        hit = valid & (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1.0 + 1e-6) & (t > 0.02)
        if not np.any(hit):
            misses.append((k, d.tolist()))
            continue
        hit_idx = np.where(hit)[0]
        best = hit_idx[np.argmin(t[hit_idx])]
        # Front-face means normal points back toward the eye (dot(d, fn) < 0)
        if np.dot(d, fn[best]) >= 0.0:
            backfaces.append((k, d.tolist(), float(t[best]), int(mats[best])))
        if mats[best] == 1:
            glass_hits += 1
        else:
            solid_hits += 1

    print(f"Closed-shell raycast ({n_rays} rays): solid={solid_hits}, glass={glass_hits}, misses={len(misses)}, backfaces={len(backfaces)}")
    if misses:
        print("  Sample misses (ray dir):", misses[:8])
    if backfaces:
        print("  Sample backfaces (ray dir, dist, is_glass):", backfaces[:8])
    assert len(misses) == 0, f"{len(misses)} rays escaped through gaps!"
    assert len(backfaces) == 0, f"{len(backfaces)} rays hit a back-facing triangle first!"


if __name__ == "__main__":
    ext = exterior()
    write("cub.glb", ext, reach=REACH_EXT)
    inside_parts = cockpit()
    verify_closed_shell(inside_parts, EYE, 2000)
    write("cub_cockpit.glb", inside_parts, EYE, reach=REACH_IN)
    paint()
