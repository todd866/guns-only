#!/usr/bin/env python3
"""Makes the pilot who talks with his hands: a helmet, two arms and two gloves with every finger joint a part of its own,
because the signs are the whole of what he is for. Sizes are an ordinary man's in thick gloves.

    python3 signer.py

Writes signer.glb, signer_color.png and signer_detail.png beside itself. Each part is modelled about the joint it turns on; where each one goes
is worked out in guns-render/src/jets/signs.rs.
"""
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
# Name: display colour, roughness.
PALETTE = {"palm": (246, 232, 200, 175), "back": (214, 164, 82, 185), "sleeve": (92, 104, 78, 200), "shell": (214, 216, 212, 80), "mask": (34, 36, 38, 150),
           "strap": (52, 56, 48, 180), "edge": (70, 72, 72, 120), "seam": (120, 84, 40, 190)}
NAMES = list(PALETTE)
CELL = 16


def unit(v):
    long = math.sqrt(sum(x * x for x in v)) or 1
    return [x / long for x in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


class Part:
    """Triangles in body axes: right, up, ahead."""

    def __init__(self, name):
        self.name, self.places, self.normals, self.uvs, self.indices, self.visor = name, [], [], [], [], []

    def corner(self, p, n, paint):
        self.places.append(list(p))
        self.normals.append(unit(n))
        self.uvs.append(((NAMES.index(paint) + 0.5) / len(NAMES), 0.5))
        return len(self.places) - 1

    def triangle(self, a, b, c, into=None):
        p, q, r = (self.places[i] for i in (a, b, c))
        n = cross([q[j] - p[j] for j in range(3)], [r[j] - p[j] for j in range(3)])
        faces = sum(n[j] * sum(self.normals[i][j] for i in (a, b, c)) for j in range(3))
        (self.indices if into is None else into).extend([a, b, c] if faces >= 0 else [a, c, b])

    def grid(self, rows, into=None):
        """Rows of corners, joined to their neighbours."""
        for one, two in zip(rows, rows[1:]):
            for k in range(len(one) - 1):
                self.triangle(one[k], two[k], one[k + 1], into)
                self.triangle(one[k + 1], two[k], two[k + 1], into)

    def surface(self, f, us, vs, paint, into=None):
        """f(u, v) is a place; its normal is felt for, and turned away from the middle that f(None, None) gives."""
        middle, e, rows = f(None, None), 1e-4, []
        for u in us:
            row = []
            for v in vs:
                p = f(u, v)
                n = cross([a - b for a, b in zip(f(u + e, v), f(u - e, v))], [a - b for a, b in zip(f(u, v + e), f(u, v - e))])
                out = [a - b for a, b in zip(p, middle)]
                if sum(x * x for x in n) < 1e-22:
                    n = out
                if sum(a * b for a, b in zip(n, out)) < 0:
                    n = [-x for x in n]
                row.append(self.corner(p, n, paint(u, v) if callable(paint) else paint))
            rows.append(row)
        self.grid(rows, into)

    def ball(self, at, r, paint, rounds=16, highs=10):
        def f(u, v):
            if u is None:
                return at
            return (at[0] + r[0] * math.sin(u) * math.sin(v), at[1] + r[1] * math.cos(u), at[2] + r[2] * math.sin(u) * math.cos(v))
        self.surface(f, [math.pi * (i + .02 * (i == 0) - .02 * (i == highs)) / highs for i in range(highs + 1)], [math.tau * k / rounds for k in range(rounds + 1)], paint)

    def rod(self, a, b, r0, r1, paint, rounds=12, ends=4):
        """A sausage from one place to another, round at both ends."""
        way = unit([q - p for p, q in zip(a, b)])
        side = unit(cross(way, [0, 0, 1] if abs(way[2]) < .9 else [1, 0, 0]))
        other = cross(way, side)
        long = math.sqrt(sum((q - p) ** 2 for p, q in zip(a, b)))
        rings = [(-r0 * math.cos(t), r0 * math.sin(t)) for t in (math.pi / 2 * (i + .04 * (i == 0)) / ends for i in range(ends + 1))]
        rings += [(long + r1 * math.sin(t), r1 * math.cos(t)) for t in (math.pi / 2 * (i - .04 * (i == ends)) / ends for i in range(ends + 1))]
        rows = []
        for i, (along, r) in enumerate(rings):
            before, after = rings[max(i - 1, 0)], rings[min(i + 1, len(rings) - 1)]
            slope = -(after[1] - before[1]) / ((after[0] - before[0]) or 1e-9)
            row = []
            for k in range(rounds + 1):
                c, s = math.cos(math.tau * k / rounds), math.sin(math.tau * k / rounds)
                out = [side[j] * c + other[j] * s for j in range(3)]
                n = [out[j] + way[j] * max(min(slope, 20), -20) for j in range(3)]
                p = [a[j] + way[j] * along + out[j] * r for j in range(3)]
                row.append(self.corner(p, n, paint(unit(n)) if callable(paint) else paint))
            rows.append(row)
        self.grid(rows)

    def slab(self, rings, paint, rounds=20, power=3.2):
        """Rounded boxes one after another up y: (y, half width, half depth, x, z)."""
        rows, power = [], 2 / power
        for i, (y, w, d, x, z) in enumerate(rings):
            before, after = rings[max(i - 1, 0)], rings[min(i + 1, len(rings) - 1)]
            rise = (after[0] - before[0]) or 1e-9
            slope = -((after[1] + after[2]) - (before[1] + before[2])) / 2 / rise
            row = []
            for k in range(rounds + 1):
                c, s = math.cos(math.tau * k / rounds), math.sin(math.tau * k / rounds)
                px, pz = math.copysign(abs(c) ** power, c), math.copysign(abs(s) ** power, s)
                n = [math.copysign(abs(c) ** (2 - power), c) / w * min(w, d), max(min(slope, 6), -6), math.copysign(abs(s) ** (2 - power), s) / d * min(w, d)]
                row.append(self.corner((x + w * px, y, z + d * pz), n, paint(unit(n), y) if callable(paint) else paint))
            rows.append(row)
        self.grid(rows)


def mirrored(part, name):
    out = Part(name)
    out.places = [[-x, y, z] for x, y, z in part.places]
    out.normals = [[-x, y, z] for x, y, z in part.normals]
    out.uvs = list(part.uvs)
    out.indices = [i for a, b, c in zip(*[iter(part.indices)] * 3) for i in (a, c, b)]
    return out


# A hand, by its own axes: the thumb is at -x, the fingers point up y, and the palm faces z. Where each finger starts, how long
# its three pieces are, and how thick. Keep in step with signs.rs.
FINGERS = [((-.034, .030, .006), (.050, .036, .0), (.0150, .0135)), ((-.036, .104, .0), (.044, .028, .021), (.0122, .0108)), ((-.0125, .109, .0), (.049, .032, .022), (.0125, .0110)),
           ((.0125, .106, .0), (.045, .030, .021), (.0120, .0106)), ((.036, .097, .0), (.035, .023, .019), (.0112, .0100))]


def hand():
    glove = lambda n, y=0: "palm" if n[2] > .25 else "back"
    palm = Part("signer_palm_r")
    palm.slab([(-.086, .001, .001, 0, 0), (-.085, .041, .031, 0, 0), (-.040, .036, .028, 0, 0), (-.012, .033, .024, 0, 0), (.012, .037, .021, 0, .001), (.045, .046, .020, 0, .001), (.085, .049, .0175, 0, 0),
               (.104, .047, .0145, 0, 0), (.112, .040, .009, 0, 0), (.114, .001, .001, 0, 0)], lambda n, y: "seam" if -.05 < y < -.03 else glove(n))
    # The ball of the thumb.
    palm.rod((-.022, .022, .009), (-.034, .040, .010), .0195, .0170, glove)
    parts = [palm]
    for i, (_, long, (r0, r1)) in enumerate(FINGERS):
        for j, piece in enumerate(p for p in long if p):
            part = Part(f"signer_finger{i}{j}_r")
            a, b = r0 + (r1 - r0) * j / 3, r0 + (r1 - r0) * (j + 1) / 3
            part.rod((0, 0, 0), (0, piece, 0), a, b, glove)
            parts.append(part)
    return parts


def arm():
    # Both hang along y from the joint nearer the body.
    upper, fore = Part("signer_upper_r"), Part("signer_fore_r")
    upper.rod((0, 0, 0), (0, .28, 0), .062, .050, "sleeve", 14)
    fore.rod((0, 0, 0), (0, .20, 0), .049, .038, "sleeve", 14)
    fore.rod((0, .195, 0), (0, .205, 0), .041, .041, "strap", 14)
    return [upper, fore]


def head():
    """About the neck."""
    h = Part("signer_head")
    at, r = (0, .165, .0), (.128, .150, .160)
    # The shell is cut away in front, below the brow.
    def shell(u, v):
        if u is None:
            return at
        return (at[0] + r[0] * math.sin(u) * math.sin(v), at[1] + r[1] * math.cos(u), at[2] + r[2] * math.sin(u) * math.cos(v))
    highs = [.02 + (math.pi * .84 - .02) * i / 16 for i in range(17)]
    h.surface(shell, highs[:7], [math.tau * k / 28 for k in range(29)], "shell")
    h.surface(shell, highs[6:], [.62 + (math.tau - 1.24) * k / 24 for k in range(25)], "shell")
    # The rolled edge round the face.
    brow = [shell(highs[6], -.62 + 1.24 * k / 8) for k in range(9)]
    sides = [[shell(u, s * .62) for u in highs[6:]] for s in (1, -1)]
    for line in [brow] + sides:
        for a, b in zip(line, line[1:]):
            h.rod(a, b, .0065, .0065, "edge", 6, 2)
    # An ear cup each side, which is what he taps.
    for s in (1, -1):
        h.ball((s * .112, .118, -.012), (.030, .046, .042), "shell", 14, 8)
        h.rod((s * .108, .085, .03), (s * .060, .070, .118), .008, .008, "strap", 6, 2)
    h.rod((0, -.03, -.015), (0, .06, -.01), .056, .060, "strap", 12, 2)
    # The visor is down. It is darker than anything else and says which way he is looking.
    def visor(u, v):
        if u is None:
            return at
        return (at[0] + 1.03 * r[0] * math.sin(u) * math.sin(v), at[1] + 1.02 * r[1] * math.cos(u), at[2] + 1.05 * r[2] * math.sin(u) * math.cos(v))
    h.surface(visor, [.98 + .78 * i / 8 for i in range(9)], [-.98 + 1.96 * k / 16 for k in range(17)], "mask", h.visor)
    # Mask and hose.
    h.ball((0, .088, .118), (.050, .052, .050), "mask", 14, 8)
    h.rod((0, .080, .150), (0, .066, .166), .024, .020, "edge", 10, 2)
    points = [(0, .050, .150), (.004, .010, .150), (.012, -.035, .128), (.024, -.085, .105)]
    for a, b in zip(points, points[1:]):
        h.rod(a, b, .0165, .0165, "mask", 8, 2)
    return h


def body():
    """About the eye, with the seat he sits in."""
    b = Part("signer_body")
    for y0, y1, wide, deep, z0, z1 in ((-.90, -.12, .23, .055, -.20, -.29), (-.10, .10, .13, .05, -.27, -.29)):
        b.slab([(y0, .001, .001, 0, z0), (y0 + .005, wide, deep, 0, z0), (y1 - .005, wide, deep, 0, z1), (y1, .001, .001, 0, z1)], "edge", 16, 7)
    b.slab([(-.80, .001, .001, 0, -.05), (-.79, .17, .13, 0, -.05), (-.50, .19, .14, 0, -.06), (-.30, .20, .13, 0, -.07), (-.23, .16, .10, 0, -.075), (-.185, .080, .070, 0, -.07), (-.18, .001, .001, 0, -.07)], "sleeve", 24, 2.6)
    for s in (1, -1):
        b.rod((s * .10, -.26, -.07), (s * .19, -.325, -.07), .075, .072, "sleeve", 12)
        b.rod((s * .085, -.262, .015), (s * .07, -.62, .10), .022, .022, "strap", 8, 2)
    return b


def write(parts):
    """The file has the pilot's right at -X."""
    data, views, accessors, meshes, nodes = b"", [], [], [], []

    def add(blob, kind, component, count, **more):
        nonlocal data
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(blob)})
        accessors.append({"bufferView": len(views) - 1, "componentType": component, "count": count, "type": kind, **more})
        data += blob + b"\0" * (-len(blob) % 4)
        return len(accessors) - 1

    triangles = 0
    for p in parts:
        places = [(-x, y, z) for x, y, z in p.places]
        low, high = ([f(q[j] for q in places) for j in range(3)] for f in (min, max))
        attributes = {"POSITION": add(b"".join(struct.pack("<3f", *q) for q in places), "VEC3", 5126, len(places), min=low, max=high),
                      "NORMAL": add(b"".join(struct.pack("<3f", -x, y, z) for x, y, z in p.normals), "VEC3", 5126, len(places)),
                      "TEXCOORD_0": add(b"".join(struct.pack("<2f", *q) for q in p.uvs), "VEC2", 5126, len(places))}
        primitives = []
        for material, list_ in ((0, p.indices), (1, p.visor)):
            if list_:
                turned = [i for a, b, c in zip(*[iter(list_)] * 3) for i in (a, c, b)]
                primitives.append({"attributes": attributes, "indices": add(struct.pack(f"<{len(turned)}H", *turned), "SCALAR", 5123, len(turned)), "material": material})
                triangles += len(turned) // 3
        meshes.append({"primitives": primitives})
        nodes.append({"name": p.name, "mesh": len(meshes) - 1})
    doc = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes, "materials": [{"name": "plain"}, {"name": "visor"}],
           "buffers": [{"byteLength": len(data)}], "bufferViews": views, "accessors": accessors}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(os.path.join(HERE, "signer.glb"), "wb") as f:
        f.write(struct.pack("<3I", 0x46546C67, 2, 28 + len(text) + len(data)) + struct.pack("<2I", len(text), 0x4E4F534A) + text + struct.pack("<2I", len(data), 0x004E4942) + data)
    print("signer.glb", triangles, "triangles", len(parts), "parts", 28 + len(text) + len(data), "bytes")


def png(name, pixels, wide, high):
    rows = b"".join(b"\0" + bytes(pixels[y * wide * 4:(y + 1) * wide * 4]) for y in range(high))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    with open(os.path.join(HERE, name), "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", wide, high, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


right = arm() + hand()
write([body(), head()] + right + [mirrored(p, p.name[:-1] + "l") for p in right])
WIDE = CELL * len(NAMES)
png("signer_color.png", [v for _ in range(CELL) for name in NAMES for _ in range(CELL) for v in PALETTE[name]], WIDE, CELL)
png("signer_detail.png", [128, 128, 255, 0] * (WIDE * CELL), WIDE, CELL)
