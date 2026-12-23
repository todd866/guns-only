#!/usr/bin/env python3
"""Makes the small high-wing aeroplane with a tail wheel, outside and in: cub.glb, cub_cockpit.glb, cub_color.webp and
cub_detail.webp, beside itself.

    python3 cub.py          (needs pillow)

Its length, span and wheels are where the simulation has them, from published figures. The shape between them is from
memory, and the paint is nobody's. It is meant to be small: steel tubes, cloth and flat glass need few corners.
Everything here is in body axes, metres from the centre of gravity: right, up, ahead.
"""
import json
import math
import random
import struct
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
SIZE = 1024
# Name: display colour, roughness. Each has a square of its own in the bottom rows of the picture.
PALETTE = {
    "red": (142, 34, 24, 70), "cream": (214, 206, 184, 75), "black": (20, 21, 22, 150), "panel": (30, 31, 33, 170), "metal": (148, 150, 152, 80),
    "tube": (92, 98, 94, 120), "tyre": (26, 26, 27, 220), "seat": (74, 60, 44, 225), "floor": (92, 78, 60, 210), "lining": (150, 144, 128, 215),
    "engine": (62, 62, 62, 140), "white": (222, 222, 216, 120), "needle": (236, 236, 228, 150), "skin": (168, 120, 92, 200), "jacket": (64, 74, 62, 230),
    "cap": (40, 48, 66, 230), "blade": (34, 35, 36, 110), "tip": (206, 160, 40, 110), "headset": (46, 58, 48, 120), "knob": (150, 30, 24, 90),
}
NAMES = list(PALETTE)
CELL = 64
# Where things are in the picture, pixels: left, top, wide, high.
DIALS = {name: (i * 170 + 2, 2, 166, 166) for i, name in enumerate(["speed", "height", "rpm", "climb", "oil", "slip"])}
TOP, UNDER, SIDE = (0, 176, 640, 250), (0, 430, 640, 180), (0, 614, 1024, 214)
# The pilot's eye, in the front seat.
EYE = (0.0, 0.40, -0.06)
SILL = 0.02
FIRE = 1.10
# Places are stored in two bytes, as shares of this.
REACH = 7.0


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    n = math.sqrt(sum(x * x for x in a)) or 1.0
    return tuple(x / n for x in a)


def cell(name):
    i = NAMES.index(name or "cream")
    return ((i % 16 + 0.5) * CELL / SIZE, (SIZE - CELL * (1.5 + i // 16)) / SIZE)


def within(area, u, v):
    """A place in one of the drawn areas, 0..1 across and down."""
    x, y, w, h = area
    return ((x + 1 + u * (w - 2)) / SIZE, (y + 1 + v * (h - 2)) / SIZE)


class Part:
    """One piece that moves as a whole, about `at`."""

    def __init__(self, name, at=(0, 0, 0), axis=None, limits=(0, 0)):
        self.name, self.at, self.axis, self.limits = name, at, axis, limits
        self.lists = {}

    def corner(self, p, n, uv, material):
        """Corners that are the same are kept once."""
        points, known, order = self.lists.setdefault(material, ([], {}, []))
        n = unit(n)
        key = tuple(round(x, 4) for x in (*p, *n, *uv))
        if key not in known:
            known[key] = len(points)
            points.append((sub(p, self.at), n, uv))
        return known[key]

    def triangle(self, corners, material="plain"):
        """Each corner is a place, the way it faces and its place in the picture. Outside is where they face."""
        a, b, c = (x[0] for x in corners)
        n = cross(sub(b, a), sub(c, a))
        if sum(x * x for x in n) < 1e-14:
            return
        faces = sum(n[i] * sum(x[1][i] for x in corners) for i in range(3))
        ids = [self.corner(*x, material) for x in corners]
        self.lists[material][2].extend(ids if faces >= 0 else (ids[0], ids[2], ids[1]))

    def quad(self, points, paint, toward, material="plain", uvs=None, both=False):
        """Flat, facing `toward`."""
        n = unit(cross(sub(points[1], points[0]), sub(points[-1], points[0])))
        if sum(a * b for a, b in zip(n, toward)) < 0:
            n = tuple(-x for x in n)
        for way in (n, tuple(-x for x in n)) if both else (n,):
            c = [(p, way, uvs[i] if uvs else cell(paint)) for i, p in enumerate(points)]
            for k in range(1, len(c) - 1):
                self.triangle((c[0], c[k], c[k + 1]), material)

    def tube(self, a, b, r, paint, sides=6, flat=1.0, r2=None):
        """A round bar, or one squashed to `flat` of its width across the wind."""
        d = unit(sub(b, a))
        s = unit(cross(d, (0, 0, 1) if abs(d[2]) < 0.9 else (0, 1, 0)))
        t = cross(d, s)
        ends = []
        for p, k in ((a, r), (b, r2 or r)):
            ring = []
            for i in range(sides):
                w = i / sides * math.tau
                x, y = math.cos(w), math.sin(w)
                n = tuple(x * s[j] + y * t[j] / flat for j in range(3))
                ring.append((tuple(p[j] + k * (x * s[j] * flat + y * t[j]) for j in range(3)), n, cell(paint)))
            ends.append(ring)
        for i in range(sides):
            j = (i + 1) % sides
            self.triangle((ends[0][i], ends[0][j], ends[1][j]))
            self.triangle((ends[0][i], ends[1][j], ends[1][i]))

    def loft(self, rings, paint, uv=None, inside=False, keep=lambda i, k: True):
        """Rings of places from front to back, each with as many. Smooth."""
        n = len(rings[0])
        def normal(i, k):
            along = sub(rings[min(i + 1, len(rings) - 1)][k], rings[max(i - 1, 0)][k])
            around = sub(rings[i][(k + 1) % n], rings[i][k - 1])
            v = cross(along, around)
            middle = tuple(sum(p[j] for p in rings[i]) / n for j in range(3))
            out = sub(rings[i][k], middle)
            s = 1 if sum(a * b for a, b in zip(v, out)) >= 0 else -1
            return tuple(x * s * (-1 if inside else 1) for x in v)
        for i in range(len(rings) - 1):
            for k in range(n):
                if not keep(i, k):
                    continue
                m = (k + 1) % n
                name = paint(i, k) if callable(paint) else paint
                put = lambda a, b: (rings[a][b % n], normal(a, b % n), uv(a, b) if uv else cell(name))
                self.triangle((put(i, k), put(i, k + 1), put(i + 1, k + 1)))
                self.triangle((put(i, k), put(i + 1, k + 1), put(i + 1, k)))

    def lid(self, ring, paint, toward):
        self.quad(ring, paint, toward)

    def box(self, low, high, paint, tilt=0.0):
        x, y, z = zip(low, high)
        at = lambda i, j, k: (x[i], y[j] + tilt * (z[k] - z[0]), z[k])
        for f, way in ((((0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)), (-1, 0, 0)), (((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)), (1, 0, 0)),
                       (((0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)), (0, -1, 0)), (((0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)), (0, 1, 0)),
                       (((0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)), (0, 0, -1)), (((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), (0, 0, 1))):
            self.quad([at(*c) for c in f], paint, way)


def ring(z, half, low, high, sides=16, square=2.6):
    """A cross-section: a rounded box."""
    out = []
    for k in range(sides):
        a = k / sides * math.tau
        s, c = math.sin(a), math.cos(a)
        e = 2 / square
        x, y = math.copysign(abs(s) ** e, s), math.copysign(abs(c) ** e, c)
        out.append((half * x, (low + high) / 2 + (high - low) / 2 * y, z))
    return out


# From the propeller back. Half width, bottom, top.
NOSE = [(1.86, .20, -.20, .20), (1.80, .33, -.30, .27), (1.60, .37, -.40, .31), (1.35, .38, -.48, .33), (FIRE, .385, -.54, .35)]
CABIN = [(FIRE, .385, -.54, SILL), (.44, .395, -.61, SILL), (-.49, .395, -.61, SILL), (-1.45, .37, -.52, SILL)]
BACK = [(-1.45, .37, -.52, .60), (-2.1, .30, -.42, .44), (-3.0, .20, -.28, .31), (-3.9, .11, -.13, .22), (-4.5, .045, -.02, .16)]


def side_uv(rings):
    def at(i, k):
        p = rings[i][k % len(rings[i])]
        return within(SIDE, (2.0 - p[2]) / 7.0, min(max((.75 - p[1]) / 1.4, 0), 1))
    return at


def fuselage(s, near):
    sides = 16 if near else 8
    for shape in (NOSE, CABIN, BACK):
        rings = [ring(*r[:2], *r[2:], sides=sides) for r in (shape if near else shape[::2] + shape[-1:])]
        # The cabin is open at the top, and where the door is.
        s.loft(rings, "red", uv=side_uv(rings), keep=lambda i, k: shape is not CABIN or not (k in (0, 1, 14, 15) or i == 1 and 2 <= k < 6))
    front = ring(1.86, .20, -.20, .20, sides=sides)
    s.lid(front, "black", (0, 0, 1))
    if not near:
        return
    # Where the air goes in, the pipes, and the tops of the cylinders on each side.
    for side in (-1, 1):
        s.box((side * .19 - .10, -.06, 1.80), (side * .19 + .10, .10, 1.868), "black")
        for z in (1.62, 1.30):
            s.box((min(side * .30, side * .47), -.04, z - .12), (max(side * .30, side * .47), .13, z + .10), "engine")
        s.tube((side * .22, -.42, 1.45), (side * .20, -.66, 1.22), .035, "metal")


def walls(s):
    rings = [[(.96 * x, y + (.02 if y < -.3 else 0), z) for x, y, z in ring(*r)] for r in CABIN]
    s.loft(rings, lambda i, k: "floor" if 5 <= k < 11 else "lining", inside=True, keep=lambda i, k: 2 <= k < 14 and not (i == 1 and k < 6))


def glasshouse(s, near):
    """Flat windows between steel tubes. The wing is its roof."""
    top = .60
    for side in (-1, 1):
        way = (side, 0, 0)
        x = side * .385
        # The windscreen's side, the front window and the back one. The right front one is the door.
        s.quad([(x, .10, .98), (x, .56, .47), (x, SILL, .47), (x, SILL, 1.02)], "", way, "canopy_glass")
        if side < 0:
            s.quad([(x, SILL, .45), (x, top, .45), (x, top, -.50), (x, SILL, -.50)], "", way, "canopy_glass")
        s.quad([(x, SILL, -.52), (x, top, -.52), (x, top, -.98), (x * .95, SILL + .1, -1.42), (x * .95, SILL, -1.44)], "", way, "canopy_glass")
        r = .014
        for a, b in [((x, SILL, 1.05), (x, .60, .46)), ((x, SILL, .46), (x, .60, .46)), ((x, SILL, -.51), (x, .60, -.51)), ((x, SILL, -1.44), (x, .60, -.98)), ((x, SILL, 1.08), (x, SILL, -1.44))]:
            s.tube(a, b, r, "tube", 6 if near else 3)
    # The V behind the windscreen, which everybody who has flown one remembers.
    for side in (-1, 1):
        s.tube((side * .05, .335, 1.06), (side * .30, .60, .46), .012, "tube", 6 if near else 3)
    s.quad([(-.30, .33, 1.06), (.30, .33, 1.06), (.36, .60, .46), (-.36, .60, .46)], "", (0, 1, 1), "canopy_glass")
    for side in (-1, 1):
        s.quad([(side * .30, .33, 1.06), (side * .385, .08, 1.02), (side * .385, .58, .47), (side * .36, .60, .46)], "", (side, .6, .4), "canopy_glass")


# Share of the chord, and height as a share of it: thick, and flat underneath.
AIRFOIL = [(0, .030), (.02, .066), (.08, .098), (.2, .122), (.35, .124), (.55, .102), (.74, .066), (.74, .004), (.35, .0), (.08, .004), (.02, .014)]
CHORD, LEAD, LOW = 1.60, .45, .585


def lean(x):
    return .017 * abs(x)


def wing_uv(x, share, upper):
    u = abs(x) / 5.4
    return within(TOP if upper else UNDER, u, share)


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
        roof = [[(x, LOW + h * CHORD, LEAD - c * CHORD) for c, h in foil] for x in (.42, -.42)]
        s.loft(roof, "cream", keep=lambda i, k: True)


def hinged(names, near, part, spans):
    """The back quarter of the wing, which moves."""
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
                a = [foot[i] + (( side * 2.62, LOW + .05, z)[i] - foot[i]) * .55 for i in range(3)]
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
    """A thin shape with a soft edge: `flat` is the axis it is thin in."""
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


def door():
    """In two halves: the window goes up under the wing, and the rest hangs down."""
    x = .392
    up = Part("hatch_up", (x, .60, 0))
    up.quad([(x, SILL + .01, .44), (x, .59, .44), (x, .59, -.49), (x, SILL + .01, -.49)], "", (1, 0, 0), "canopy_glass")
    for a, b in [((x, SILL, .44), (x, .59, .44)), ((x, SILL, -.49), (x, .59, -.49)), ((x, SILL + .01, .44), (x, SILL + .01, -.49)), ((x, .59, .44), (x, .59, -.49))]:
        up.tube(a, b, .012, "tube", 5)
    down = Part("hatch_down", (x, -.52, 0))
    face = [(x + .008, SILL, .44), (x + .008, SILL, -.49), (x + .008, -.52, -.44), (x + .008, -.52, .40)]
    down.quad(face, "red", (1, 0, 0), uvs=[within(SIDE, (2.0 - z) / 7.0, (.75 - y) / 1.4) for _, y, z in face])
    down.quad([(x - .008, y, z) for _, y, z in face], "lining", (-1, 0, 0))
    return [up, down]


def pilot():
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
    glasshouse(s, near)
    parts = [s] + tail(s, near) + hinged((-10, 50), near, "flaperon", (.45, 2.68)) + hinged((-18, 18), near, "aileron", (2.74, 4.95)) + wheels(near) + [propeller(near)]
    parts += door()
    # What is under the windows, seen from outside. It goes with the people when somebody sits inside.
    tub = Part("cockpit_tub")
    walls(tub)
    parts += [tub, pilot()]
    return parts


def dial(s, name, x, y, r):
    """A printed face with a rim, and a needle of its own."""
    z = PANEL
    n = 20
    place = lambda k, q: (x + q * r * math.sin(k / n * math.tau), y + q * r * math.cos(k / n * math.tau))
    uv = lambda k: within(DIALS[name], .5 + .5 * math.sin(k / n * math.tau), .5 - .5 * math.cos(k / n * math.tau))
    # He looks ahead, so his right is the picture's right.
    s.quad([(*place(k, 1), z - .004) for k in range(n)], "", (0, 0, -1), uvs=[uv(k) for k in range(n)])
    for k in range(n):
        a, b, c, d = (*place(k, 1), z - .004), (*place(k + 1, 1), z - .004), (*place(k + 1, 1.12), z - .012), (*place(k, 1.12), z - .012)
        s.quad([a, b, c, d], "metal" if name == "slip" else "black", (0, 0, -1))
        e, f = (*place(k + 1, 1.16), z), (*place(k, 1.16), z)
        s.quad([d, c, e, f], "panel", (*[p - q for p, q in zip(place(k, 1), (x, y))], -.02))


def needle(name, x, y, r, back=.25, wide=.045, paint="needle", up=.008):
    z = PANEL - .004 - up
    p = Part("live_" + name, (x, y, z))
    p.quad([(x - wide * r, y - back * r, z), (x - wide * r, y + .6 * r, z), (x, y + .88 * r, z), (x + wide * r, y + .6 * r, z), (x + wide * r, y - back * r, z)], paint, (0, 0, -1))
    return p


PANEL = .70


def cockpit():
    """What is inside, round the front seat. The rest is the aeroplane itself."""
    s = Part("inside")
    walls(s)
    # The roof over the cabin has cloth, a carry-through tube, and a window in it.
    s.quad([(-.385, .580, .45), (.385, .580, .45), (.385, .580, -.98), (-.385, .580, -.98)], "lining", (0, -1, 0))
    for z in (.46, -.51):
        s.tube((-.385, .57, z), (.385, .57, z), .016, "tube", 8)
    for side in (-1, 1):
        s.tube((side * .37, SILL - .02, 1.0), (side * .37, -.55, .40), .013, "tube")
        s.tube((side * .37, -.55, .40), (side * .37, SILL - .02, -.50), .013, "tube")
    # The panel, with a lip of padding, and the firewall under it.
    outline = [(-.375, -.12), (-.375, .20), (-.27, .295), (0, .325), (.27, .295), (.375, .20), (.375, -.12)]
    s.quad([(x, y, PANEL) for x, y in outline], "panel", (0, 0, -1))
    for (x0, y0), (x1, y1) in zip(outline[1:], outline[2:-1]):
        s.quad([(x0, y0 + .012, PANEL - .03), (x1, y1 + .012, PANEL - .03), (x1, y1 + .02, 1.07), (x0, y0 + .02, 1.07)], "black", (0, 1, 0))
        s.quad([(x0, y0 + .012, PANEL - .03), (x1, y1 + .012, PANEL - .03), (x1, y1 - .012, PANEL - .03), (x0, y0 - .012, PANEL - .03)], "black", (0, 0, -1))
        s.quad([(x0, y0 - .012, PANEL - .03), (x1, y1 - .012, PANEL - .03), (x1, y1 - .012, PANEL), (x0, y0 - .012, PANEL)], "black", (0, -1, 0))
    s.quad([(-.375, -.55, 1.04), (.375, -.55, 1.04), (.375, -.10, 1.04), (-.375, -.10, 1.04)], "lining", (0, 0, -1))
    parts = [s]
    big, small = .062, .044
    for name, x, y, r in (("height", -.15, .195, big), ("speed", .0, .215, big), ("rpm", .15, .195, big), ("climb", -.255, .075, small), ("oil", .255, .075, small), ("slip", 0, .075, small)):
        dial(s, name, x, y, r)
        if name == "slip":
            ball = Part("live_ball", (x, y - .012, PANEL - .012))
            ball.quad([(x + .008 * math.cos(k / 10 * math.tau), y - .012 + .008 * math.sin(k / 10 * math.tau), PANEL - .012) for k in range(10)], "black", (0, 0, -1))
            parts.append(ball)
        else:
            parts.append(needle(name, x, y, r))
    parts.append(needle("thousands", -.15, .195, big * .62, wide=.09, up=.005))
    # Knobs and a compass on top.
    for x, paint in ((-.12, "knob"), (-.05, "black"), (.10, "metal"), (.17, "black")):
        s.tube((x, -.02, PANEL), (x, -.02, PANEL - .05), .012, paint, 8)
        s.lid([(x + .012 * math.cos(k / 8 * math.tau), -.02 + .012 * math.sin(k / 8 * math.tau), PANEL - .05) for k in range(8)], paint, (0, 0, -1))
    # Stick, throttle, flap lever and trim.
    stick = Part("stick", (0, -.52, .38))
    stick.tube((0, -.52, .38), (0, -.22, .30), .014, "tube", 8)
    stick.tube((0, -.22, .30), (0, -.09, .285), .019, "black", 8, r2=.021)
    throttle = Part("throttle", (-.355, -.16, .22))
    throttle.tube((-.355, -.16, .22), (-.345, -.02, .22), .008, "metal", 6)
    throttle.tube((-.36, -.01, .22), (-.32, -.01, .22), .020, "black", 8)
    flap = Part("flap_lever", (-.30, -.45, .05))
    flap.tube((-.30, -.45, .05), (-.30, -.20, .30), .011, "metal", 6)
    flap.tube((-.30, -.20, .30), (-.30, -.12, .38), .016, "black", 8)
    parts += [stick, throttle, flap]
    for side in (-1, 1):
        s.tube((side * .13, -.50, .86), (side * .13, -.34, .90), .012, "metal", 5)
        s.box((side * .13 - .05, -.36, .885), (side * .13 + .05, -.26, .91), "metal")
    s.box((-.20, -.42, -.30), (.20, -.33, .16), "seat")
    s.box((-.20, -.36, -.36), (.20, .10, -.29), "seat")
    return parts


def write(name, parts, eye=None):
    """`eye` is given when places are measured from there."""
    blob, views, accessors, nodes, meshes = bytearray(), [], [], [], []
    materials = ["plain", "canopy_glass", "tyre"]

    def store(data, **about):
        blob.extend(bytes(-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        accessors.append({"bufferView": len(views) - 1, **about})
        return len(accessors) - 1

    count = 0
    for p in parts:
        # The file has the pilot's right at -X.
        at = sub(p.at, eye) if eye else p.at
        node = {"name": p.name, "translation": [round(-at[0], 5), round(at[1], 5), round(at[2], 5)]}
        node["extras"] = {"size": REACH}
        if p.axis:
            node["extras"] |= {"axis": [-p.axis[0], p.axis[1], p.axis[2]], "min_deg": p.limits[0], "max_deg": p.limits[1]}
        primitives = []
        for material, (points, _, order) in p.lists.items():
            flip = [k for i in range(0, len(order), 3) for k in (order[i], order[i + 2], order[i + 1])]
            places = [(-q[0], q[1], q[2]) for q, _, _ in points]
            whole = lambda x, most: max(-most, min(most, round(x * most)))
            look = {"POSITION": store(b"".join(struct.pack("<3h", *(whole(v / REACH, 32767) for v in q)) for q in places), componentType=5122, normalized=True, count=len(points), type="VEC3"),
                    "NORMAL": store(b"".join(struct.pack("<3b", whole(-n[0], 127), whole(n[1], 127), whole(n[2], 127)) for _, n, _ in points), componentType=5120, normalized=True, count=len(points), type="VEC3"),
                    "TEXCOORD_0": store(b"".join(struct.pack("<2H", *(whole(v, 65535) for v in uv)) for _, _, uv in points), componentType=5123, normalized=True, count=len(points), type="VEC2")}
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
    (HERE / name).write_bytes(struct.pack("<3I", 0x46546C67, 2, 28 + len(text) + len(blob)) + struct.pack("<2I", len(text), 0x4E4F534A) + text + struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob))
    print(name, count, "triangles", (HERE / name).stat().st_size, "bytes")


def font(size):
    try:
        return ImageFont.load_default(size)
    except TypeError:
        return ImageFont.load_default()


def face(draw, name):
    """Printed markings. The needles are turned by guns-render/src/jets/dials.rs, which has the same angles."""
    x, y, w, h = DIALS[name]
    cx, cy, r = x + w / 2, y + h / 2, w / 2
    draw.rectangle((x - 2, y - 2, x + w + 2, y + h + 2), fill=(14, 15, 16, 150))
    white = (228, 226, 214, 170)

    def put(angle, a, b, wide, ink=white):
        s, c = math.sin(math.radians(angle)), -math.cos(math.radians(angle))
        draw.line((cx + a * r * s, cy + a * r * c, cx + b * r * s, cy + b * r * c), fill=ink, width=wide)

    def word(angle, out, text, size=20, ink=white):
        s, c = math.sin(math.radians(angle)), -math.cos(math.radians(angle))
        draw.text((cx + out * r * s, cy + out * r * c), text, font=font(size), fill=ink, anchor="mm")

    def arc(a, b, out, ink, wide=6):
        draw.arc((cx - out * r, cy - out * r, cx + out * r, cy + out * r), a - 90, b - 90, fill=ink, width=wide)

    if name == "speed":
        at = lambda mph: 2.0 * (mph - 20)
        arc(at(43), at(85), .97, white, 5)
        arc(at(47), at(121), .89, (52, 120, 60, 170), 6)
        arc(at(121), at(153), .89, (190, 160, 40, 170), 6)
        put(at(153), .78, .98, 5, (190, 40, 30, 170))
        for mph in range(30, 161, 10):
            put(at(mph), .76 if mph % 20 == 0 else .82, .94, 3)
            if mph % 20 == 0:
                word(at(mph), .58, str(mph), 22)
        word(0, .26, "MPH", 15)
    elif name == "height":
        for k in range(50):
            put(k * 7.2, .80 if k % 5 == 0 else .88, .96, 3 if k % 5 == 0 else 1)
        for k in range(10):
            word(k * 36, .64, str(k), 25)
        word(180, .30, "FEET", 14)
    elif name == "rpm":
        at = lambda n: -135 + n / 3000 * 270
        arc(at(1800), at(2700), .92, (52, 120, 60, 170), 6)
        put(at(2700), .76, .98, 5, (190, 40, 30, 170))
        for n in range(0, 3001, 100):
            put(at(n), .78 if n % 500 == 0 else .86, .95, 3 if n % 500 == 0 else 1)
        for n in range(0, 31, 5):
            word(at(n * 100), .58, str(n), 22)
        word(180, .55, "RPM x100", 14)
    elif name == "climb":
        for v in range(-15, 16, 5):
            put(-90 + v * 10, .76, .95, 4)
            word(-90 + v * 10, .56, str(abs(v)), 24)
        word(90, .35, "FT/MIN", 14)
    elif name == "oil":
        arc(-60, 60, .90, (52, 120, 60, 170), 8)
        for a in range(-120, 121, 30):
            put(a, .76, .95, 3)
        word(180, .50, "OIL", 24)
    else:
        draw.rounded_rectangle((x + 14, y + h * .44, x + w - 14, y + h * .74), 20, fill=(196, 198, 176, 80))
        for k in (-1, 1):
            draw.line((cx + k * 17, y + h * .44, cx + k * 17, y + h * .74), fill=(20, 20, 20, 120), width=4)
        word(0, .55, "SLIP", 18)


def paint():
    random.seed(4)
    picture = Image.new("RGBA", (SIZE, SIZE), (60, 60, 60, 160))
    draw = ImageDraw.Draw(picture)
    for name in DIALS:
        face(draw, name)
    red, cream = PALETTE["red"], PALETTE["cream"]
    # The wing from its root on the left to its tip, front edge at the top. Cloth over ribs, and a red edge.
    for area, base in ((TOP, cream), (UNDER, tuple(int(c * .93) for c in cream[:3]) + (90,))):
        x, y, w, h = area
        draw.rectangle((x, y, x + w, y + h), fill=base)
        for k in range(19):
            at = x + (k + .5) / 18 * w
            draw.line((at, y, at, y + h), fill=tuple(int(c * .90) for c in base[:3]) + (95,), width=4)
            draw.line((at + 4, y, at + 4, y + h), fill=tuple(min(int(c * 1.04), 255) for c in base[:3]) + (80,), width=2)
        for share in (.12, .55, .745):
            draw.line((x, y + share * h, x + w, y + share * h), fill=tuple(int(c * .86) for c in base[:3]) + (95,), width=3)
        draw.rectangle((x, y, x + w, y + h * .055), fill=red)
        draw.rectangle((x + w * .90, y, x + w, y + h), fill=red)
        if area is TOP:
            draw.rectangle((x + w * .87, y, x + w * .885, y + h), fill=red)
    # The body from the propeller on the left to the tail: red over cream, a thin line between, and what it has flown through.
    x, y, w, h = SIDE
    draw.rectangle((x, y, x + w, y + h), fill=red)
    line = lambda u: y + h * (.60 - .13 * u ** 1.5 + .10 * max(0, .25 - u))
    points = [(x + u / 60 * w, line(u / 60)) for u in range(61)]
    draw.polygon(points + [(x + w, y + h), (x, y + h)], fill=cream)
    draw.line([(a, b + 9) for a, b in points], fill=red, width=4)
    for u in (.129, .20, .355, .50):
        draw.line((x + u * w, y, x + u * w, y + h), fill=(90, 40, 32, 100), width=2)
    dirt = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    on = ImageDraw.Draw(dirt)
    for _ in range(420):
        a, b = x + random.random() ** .7 * w, y + h * (1 - .38 * random.random() ** 2)
        r = random.uniform(1, 7)
        on.ellipse((a - 2.2 * r, b - r * .6, a + 2.2 * r, b + r * .6), fill=(92, 88, 78, random.randint(12, 40)))
    # Oil from the engine, along the belly.
    for _ in range(60):
        a, b = x + random.uniform(.10, .22) * w, y + h * random.uniform(.82, 1)
        on.line((a, b, a + random.uniform(60, 300), b + random.uniform(-2, 3)), fill=(48, 42, 36, 26), width=random.randint(1, 4))
    rough = picture.getchannel("A")
    picture = Image.alpha_composite(picture.convert("RGB").convert("RGBA"), dirt)
    picture.putalpha(rough)
    draw = ImageDraw.Draw(picture)
    for i, name in enumerate(NAMES):
        a, b = i % 16 * CELL, SIZE - CELL * (2 + i // 16)
        draw.rectangle((a, b, a + CELL - 1, b + CELL - 1), fill=PALETTE[name])
    picture.save(HERE / "cub_color.webp", "WEBP", quality=88, method=6, alpha_quality=100, exact=True)
    Image.new("RGBA", (SIZE, SIZE), (128, 128, 255, 0)).save(HERE / "cub_detail.webp", "WEBP", lossless=True, exact=True, method=6)
    for name in ("cub_color.webp", "cub_detail.webp"):
        print(name, (HERE / name).stat().st_size, "bytes")


if __name__ == "__main__":
    write("cub.glb", exterior())
    write("cub_cockpit.glb", cockpit(), EYE)
    paint()
