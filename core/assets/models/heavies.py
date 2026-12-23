#!/usr/bin/env python3
"""Makes the big aircraft that fly in company and are never seen close: an airlifter, a tanker and the old
white jet with the dish. No real one's marks, and no real one's drawing: public lengths and spans, and shapes
from memory.

    python3 heavies.py

Writes airlifter.glb, airlifter_open.glb, tanker.glb, radar.glb, heavies_color.png and heavies_detail.png beside
itself. The open one stands on its wheels with its ramp down, and is seen close: by whoever stands on the ramp. Every
face takes one plain colour from a small palette, so the pictures are tiny.
"""
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
# Name: display colour, roughness.
PALETTE = {"grey": (128, 134, 139, 120), "dark": (52, 56, 60, 140), "white": (214, 214, 208, 95), "black": (24, 25, 27, 110),
           "metal": (150, 150, 152, 70), "glass": (16, 20, 26, 30), "pale": (168, 173, 176, 115), "oil": (70, 58, 44, 170)}
NAMES = list(PALETTE)
CELL = 16
# Heights in the open airlifter: what it stands on, and the floor of its hold.
GROUND, FLOOR = -4.35, -2.75


class Shape:
    def __init__(self):
        self.places, self.normals, self.uvs, self.indices = [], [], [], []

    def corner(self, p, n, paint):
        long = math.sqrt(sum(x * x for x in n)) or 1
        self.places.append(p)
        self.normals.append([x / long for x in n])
        self.uvs.append(((NAMES.index(paint) + 0.5) / len(NAMES), 0.5))
        return len(self.places) - 1

    def triangle(self, a, b, c):
        """Whichever way round has its outside where its corners face."""
        p, q, r = (self.places[i] for i in (a, b, c))
        u, v = ([q[j] - p[j] for j in range(3)], [r[j] - p[j] for j in range(3)])
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        faces = sum(n[j] * sum(self.normals[i][j] for i in (a, b, c)) for j in range(3))
        self.indices += [a, b, c] if faces >= 0 else [a, c, b]

    def loft(self, rings, paint, sides=20, caps=True, keep=lambda i, a: True, inside=False):
        """Rings of (z, half width, half height, y, x) from front to back. paint is a name, or a function of
        ring and angle; keep says which parts there are; inside is for walls that are seen from within."""
        pick = paint if callable(paint) else lambda i, a: paint
        rows = []
        for i, (z, rx, ry, y, x) in enumerate(rings):
            before, after = rings[max(i - 1, 0)], rings[min(i + 1, len(rings) - 1)]
            slope = -((after[1] + after[2]) - (before[1] + before[2])) / 2 / ((after[0] - before[0]) or 1)
            rows.append([((x + rx * math.sin(a), y + ry * math.cos(a), z), (math.sin(a) * max(ry, .01), math.cos(a) * max(rx, .01), slope * max(rx, ry, .01)))
                         for a in (k / sides * math.tau for k in range(sides + 1))])
        for i in range(len(rings) - 1):
            for k in range(sides):
                if not keep(i, (k + 0.5) / sides):
                    continue
                c = pick(i, (k + 0.5) / sides)
                quad = [rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]]
                a, b, d, e = (self.corner(p, [-v for v in n] if inside else n, c) for p, n in quad)
                self.triangle(a, e, b)
                self.triangle(b, e, d)
        if caps:
            for row, way in ((rows[0], 1), (rows[-1], -1)):
                mid = [sum(p[j] for p, _ in row[:-1]) / sides for j in range(3)]
                c = pick(0 if way == 1 else len(rings) - 2, 0.5)
                m = self.corner(mid, (0, 0, way), c)
                ring = [self.corner(p, (0, 0, way), c) for p, _ in row]
                for k in range(sides):
                    self.triangle(m, ring[k], ring[k + 1])

    def wing(self, root, tip, chord, thick, paint, both=True, upright=False):
        """From the leading edge at root to that at tip; chords and thicknesses at each. Six-sided section."""
        section = [(0, 0), (0.25, 0.5), (0.65, 0.38), (1, 0), (0.65, -0.28), (0.25, -0.38)]
        for side in ((1, -1) if both else (1,)):
            ends = []
            for (x, y, z), c, t in ((root, chord[0], thick[0]), (tip, chord[1], thick[1])):
                ends.append([(side * x + (h * t if upright else 0), y + (0 if upright else h * t), z - s * c) for s, h in section])
            n = len(section)
            middle = [sum(p[j] for e in ends for p in e) / 2 / n for j in range(3)]
            for k in range(n):
                a, b, c, d = ends[0][k], ends[0][(k + 1) % n], ends[1][(k + 1) % n], ends[1][k]
                self.face([a, b, c, d], paint, middle)
            self.face(ends[1], paint, middle)

    def face(self, points, paint, middle):
        """A flat one that looks away from the middle of what it belongs to."""
        u = [points[1][j] - points[0][j] for j in range(3)]
        v = [points[-1][j] - points[0][j] for j in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        here = [sum(p[j] for p in points) / len(points) - middle[j] for j in range(3)]
        if sum(a * b for a, b in zip(n, here)) < 0:
            n = [-x for x in n]
        ids = [self.corner(p, n, paint) for p in points]
        for k in range(1, len(ids) - 1):
            self.triangle(ids[0], ids[k], ids[k + 1])

    def engine(self, x, y, z, long, r, paint, streak=False):
        for side in (1, -1):
            dirty = streak and side == 1
            self.loft([(z, r * .86, r * .86, y, side * x), (z - .08 * long, r, r, y, side * x), (z - .5 * long, r, r, y, side * x),
                       (z - .8 * long, r * .8, r * .8, y, side * x), (z - long, r * .5, r * .5, y, side * x)],
                      lambda i, a: "metal" if i in (0, 3) else "oil" if dirty and .4 < a < .6 else paint, sides=12, caps=False)
            self.loft([(z - .06 * long, r * .84, r * .84, y, side * x), (z - .1 * long, .01, .01, y, side * x)], "black", sides=12, caps=False)
            self.loft([(z - long, r * .5, r * .5, y, side * x), (z - .9 * long, .01, .01, y, side * x)][::-1], "black", sides=12, caps=False)

    def pylons(self, x, y, z, up, long, paint):
        for side in (1, -1):
            self.wing((side * x, y, z), (side * x, y + up, z - .5), (long, long * .8), (.35, .35), paint, both=False, upright=True)

    def slab(self, corners, thick, paint):
        """Four corners of its top, and how thick it is."""
        below = [(x, y - thick, z) for x, y, z in corners]
        middle = [sum(p[j] for p in corners + below) / 8 for j in range(3)]
        self.face(corners, paint, middle)
        self.face(below, paint, middle)
        for k in range(4):
            self.face([corners[k], corners[(k + 1) % 4], below[(k + 1) % 4], below[k]], paint, middle)

    def wheel(self, x, y, z, r, wide):
        round = [(y + r * math.cos(k / 12 * math.tau), z + r * math.sin(k / 12 * math.tau)) for k in range(12)]
        middle = (x, y, z)
        for side in (.5, -.5):
            self.face([(x + side * wide, a, b) for a, b in round], "black", middle)
        for k in range(12):
            (a, b), (c, d) = round[k], round[(k + 1) % 12]
            self.face([(x - .5 * wide, a, b), (x + .5 * wide, a, b), (x + .5 * wide, c, d), (x - .5 * wide, c, d)], "black", middle)

    def write(self, name):
        def pack(fmt, rows):
            return b"".join(struct.pack(fmt, *r) for r in rows)
        # The file has the pilot's right at -X.
        blobs = [pack("<3f", self.places), pack("<3f", self.normals), pack("<2f", self.uvs), struct.pack(f"<{len(self.indices)}I", *self.indices)]
        views, at = [], 0
        for b in blobs:
            views.append({"buffer": 0, "byteOffset": at, "byteLength": len(b)})
            at += len(b)
        n = len(self.places)
        low, high = ([f(p[j] for p in self.places) for j in range(3)] for f in (min, max))
        doc = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "body", "mesh": 0}],
               "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
               "materials": [{"name": "skin"}], "buffers": [{"byteLength": at}], "bufferViews": views,
               "accessors": [{"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3", "min": low, "max": high},
                             {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
                             {"bufferView": 2, "componentType": 5126, "count": n, "type": "VEC2"},
                             {"bufferView": 3, "componentType": 5125, "count": len(self.indices), "type": "SCALAR"}]}
        text = json.dumps(doc, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        data = b"".join(blobs)
        with open(os.path.join(HERE, name), "wb") as f:
            f.write(struct.pack("<3I", 0x46546C67, 2, 28 + len(text) + len(data)) + struct.pack("<2I", len(text), 0x4E4F534A) + text
                    + struct.pack("<2I", len(data), 0x004E4942) + data)
        print(name, len(self.indices) // 3, "triangles", [round(h - l, 1) for l, h in zip(low, high)])


def airlifter(open=False):
    s = Shape()
    windows = lambda i, a: "glass" if i == 2 and (a < .16 or a > .84) else "grey"
    front = [(26.2, .1, .1, -.9, 0), (25.2, 1.3, 1.25, -.7, 0), (23.4, 2.5, 2.4, -.2, 0), (21.6, 3.2, 3.2, .1, 0), (18, 3.43, 3.55, .2, 0), (-6, 3.43, 3.55, .2, 0)]
    back = [(-14, 3.0, 2.9, 1.0, 0), (-21, 1.9, 1.7, 2.2, 0), (-26.5, .5, .5, 3.0, 0)]
    if open:
        hinge = (-10.5, 3.19, 3.18, .65, 0)
        s.loft(front + [hinge] + back, windows, keep=lambda i, a: i not in (6, 7) or abs(a - .5) > .17)
        hold(s, [(z, .965 * rx, .965 * ry, y, x) for z, rx, ry, y, x in [(2, 3.43, 3.55, .2, 0), front[-1], hinge] + back[:2]])
    else:
        s.loft(front + back, windows)
    # A fairing where the wing goes over, and the bulges the wheels fold into.
    s.loft([(10.5, .3, .3, 3.5, 0), (7, 2.6, 1.1, 3.6, 0), (-3, 2.6, 1.1, 3.6, 0), (-7.5, .3, .3, 3.4, 0)], "grey", 12)
    for side in (1, -1):
        s.loft([(7, .2, .2, -2.4, side * 3.2), (4, 1.1, 1.0, -2.4, side * 3.3), (-5, 1.1, 1.0, -2.4, side * 3.3), (-9, .2, .2, -2.2, side * 3.1)], "grey", 10)
    s.wing((1.5, 3.9, 8.5), (24.6, 2.4, -3.6), (11.5, 3.2), (1.5, .4), "grey")
    s.wing((24.6, 2.4, -3.6), (25.4, 5.0, -5.4), (3.0, 1.4), (.35, .15), "dark")
    s.engine(7.6, 1.2, 9.6, 6.2, 1.35, "pale")
    s.engine(14.6, .8, 5.6, 6.2, 1.35, "pale")
    s.pylons(7.6, 2.3, 7.0, 1.2, 4.5, "grey")
    s.pylons(14.6, 1.9, 3.0, 1.1, 4.0, "grey")
    s.wing((0, 3.4, -15.5), (0, 13.2, -21.5), (9.0, 6.4), (1.1, .8), "grey", both=False, upright=True)
    s.wing((0, 13.3, -20.6), (9.9, 13.0, -26.2), (6.6, 2.6), (.7, .25), "grey")
    if open:
        # To the published length and span, 53.0 and 51.8 metres.
        s.places = [(1.0188 * x, y, .9637 * z) for x, y, z in s.places]
    s.write("airlifter_open.glb" if open else "airlifter.glb")


def hold(s, rings):
    """The back of the hold, the ramp let down level with its floor, and the wheels it stands on."""
    s.loft(rings, lambda i, a: "pale" if abs(a - .5) > .3 else "metal", inside=True, caps=False, keep=lambda i, a: abs(a - .5) > (.17 if i > 1 else .1))
    z, rx, ry, y, x = rings[-1]
    s.face([(x + rx * math.sin(k / 20 * math.tau), y + ry * math.cos(k / 20 * math.tau), z + .02) for k in range(20)], "pale", (x, y, z - 9))
    s.slab([(-2.75, FLOOR, 2), (2.75, FLOOR, 2), (2.75, FLOOR, -10.4), (-2.75, FLOOR, -10.4)], .3, "metal")
    s.slab([(-2.6, FLOOR, -10.5), (2.6, FLOOR, -10.5), (2.5, FLOOR - .25, -16.8), (-2.5, FLOOR - .25, -16.8)], .35, "metal")
    # Rows for the rollers, and the edge that nobody steps over.
    for x in (-1.5, -.6, .6, 1.5):
        s.slab([(x - .11, FLOOR + .05, 2), (x + .11, FLOOR + .05, 2), (x + .11, FLOOR - .18, -16.2), (x - .11, FLOOR - .18, -16.2)], .06, "dark")
    s.slab([(-2.5, FLOOR - .215, -16.45), (2.5, FLOOR - .215, -16.45), (2.5, FLOOR - .225, -16.8), (-2.5, FLOOR - .225, -16.8)], .05, "white")
    # The rams that let it down.
    for side in (1, -1):
        s.wing((side * 2.62, FLOOR + .2, -14.4), (side * 2.75, FLOOR + 3.6, -11.8), (.16, .22), (.16, .22), "pale", both=False, upright=True)
        for z in (2.6, 1.0, -1.6, -3.2):
            for x in (2.75, 3.85):
                s.wheel(side * x, GROUND + .62, z, .62, .5)
        s.wheel(side * .42, GROUND + .5, 20.2, .5, .35)
        s.wing((side * 3.3, GROUND + .6, 2.4), (side * 3.3, -2.6, 2.4), (5.2, 5.2), (.5, .5), "pale", both=False, upright=True)
    s.wing((0, GROUND + .5, 20.4), (0, -2.8, 20.4), (.35, .35), (.3, .3), "pale", both=False, upright=True)


def liner(s, long, r, paint, belly, span, sweep, engine):
    """A jet airliner's shape: a tube with a low wing and four engines."""
    nose = long * .5
    glass = lambda i, a: "glass" if i == 2 and (a < .14 or a > .86) else belly if .36 < a < .64 else paint
    s.loft([(nose, .08, .08, -.35 * r, 0), (nose - .8, .42 * r, .42 * r, -.3 * r, 0), (nose - 2.4, .8 * r, .8 * r, -.12 * r, 0), (nose - 4.2, .97 * r, .97 * r, 0, 0),
            (nose - 7, r, 1.08 * r, 0, 0), (-.16 * long, r, 1.08 * r, 0, 0), (-.34 * long, .7 * r, .78 * r, .22 * r, 0), (-.47 * long, .22 * r, .25 * r, .5 * r, 0)], glass)
    lead = nose * .36
    s.wing((.5 * r, -.7 * r, lead + 2.5), (span * .5, 1.5, lead - sweep), (11.0, 2.6), (1.35, .3), belly)
    x1, x2, er, el = engine
    for x in (x1, x2):
        back = lead + 2.5 - (x - .5 * r) / (span * .5) * (sweep + 2.5)
        s.engine(x, -.95 * r - .35, back + el * .55, el, er, belly, streak=x == x1)
        s.pylons(x, -.95 * r - .1, back + .9, 1.0, 3.6, belly)
    s.wing((0, .8 * r, -.335 * long), (0, 4.4 * r + 1.6, -.335 * long - 5.4), (7.4, 3.2), (.8, .3), paint, both=False, upright=True)
    s.wing((.3, .5 * r, -.385 * long), (6.9, .7 * r + .8, -.385 * long - 4.3), (5.4, 2.0), (.6, .2), belly)


def tanker():
    s = Shape()
    liner(s, 48.5, 2.5, "grey", "pale", 48.0, 12.5, (8.2, 14.6, 1.05, 4.8))
    # The pipe, stowed under the tail.
    s.loft([(-15, .22, .22, -1.9, 0), (-24.5, .18, .18, -.2, 0)], "dark", 8)
    s.wing((.1, -.6, -22.3), (1.5, .3, -23.0), (1.2, .7), (.12, .08), "dark")
    s.write("tanker.glb")


def radar():
    s = Shape()
    liner(s, 46.6, 1.95, "white", "pale", 44.4, 11.8, (8.4, 14.2, .85, 4.6))
    # The dish: black, with a white band, on two legs.
    y, z = 6.0, -7.6
    top = [(0.1, .92), (2.6, .86), (4.0, .55), (4.57, .0), (4.0, -.55), (2.6, -.86), (.1, -.92)]
    sides = 32
    for (r0, h0), (r1, h1) in zip(top, top[1:]):
        for k in range(sides):
            a, b = k / sides * math.tau, (k + 1) / sides * math.tau
            band = "white" if abs(math.sin((a + b) / 2)) < .22 else "black"
            quad = [(r0, h0, a), (r1, h1, a), (r1, h1, b), (r0, h0, b)]
            ids = [s.corner((r * math.sin(t), y + h, z + r * math.cos(t)), (r * math.sin(t) * .4, h * 6, r * math.cos(t) * .4), band) for r, h, t in quad]
            s.triangle(ids[0], ids[1], ids[2])
            s.triangle(ids[0], ids[2], ids[3])
    for side in (1, -1):
        s.wing((side * .9, 1.6, z + 1.2), (side * 1.3, 5.4, z + .9), (2.4, 1.7), (.35, .3), "white", both=False, upright=True)
    s.write("radar.glb")


def png(name, pixels, wide, high):
    rows = b"".join(b"\0" + bytes(pixels[y * wide * 4:(y + 1) * wide * 4]) for y in range(high))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    with open(os.path.join(HERE, name), "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", wide, high, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


airlifter()
airlifter(open=True)
tanker()
radar()
WIDE = CELL * len(NAMES)
png("heavies_color.png", [v for _ in range(CELL) for name in NAMES for _ in range(CELL) for v in PALETTE[name]], WIDE, CELL)
png("heavies_detail.png", [128, 128, 255, 0] * (WIDE * CELL), WIDE, CELL)
