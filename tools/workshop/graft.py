"""Puts a newly made piece in the place of an old one in a finished inside.

    blender -b --python tools/workshop/graft.py -- IN.glb OUT.glb NODE MAKER

NODE is the piece's name in the file, and MAKER a function in this file that gives the new triangles, and says which of
the old ones stay. The new ones take the colour of one dot of the old texture, until `finish.py` gives each face its own room.
MAKER may also be `lens`, which makes nothing: it turns the projector's flat painted oval under the display into dark glass.
What `guns shade` worked out for the piece goes: run `guns shade OUT.glb --grow 0` afterwards.
"""

import json
import struct
import sys

import bmesh
import numpy as np
from mathutils import Vector

KINDS = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
# A dot of the fighter's colour sheet in the middle of a part that holds nothing: no light comes back out of it.
BLACK = (46607, 1040)
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


class File:
    def __init__(self, path):
        raw = open(path, "rb").read()
        size = struct.unpack_from("<I", raw, 12)[0]
        self.scene, self.body = json.loads(raw[20 : 20 + size]), raw[28 + size :]
        self.views = [self.body[v.get("byteOffset", 0) : v.get("byteOffset", 0) + v["byteLength"]] for v in self.scene["bufferViews"]]

    def read(self, accessor):
        a = self.scene["accessors"][accessor]
        return np.frombuffer(self.views[a["bufferView"]], KINDS[a["componentType"]], a["count"] * WIDE[a["type"]], a.get("byteOffset", 0)).reshape(-1, WIDE[a["type"]])

    def add(self, values, kind, shape, **more):
        self.scene["bufferViews"].append({"buffer": 0})
        self.views.append(np.ascontiguousarray(values).tobytes())
        self.scene["accessors"].append({"bufferView": len(self.views) - 1, "componentType": kind, "count": len(values), "type": shape, **more})
        return len(self.scene["accessors"]) - 1

    def tidy(self):
        """Leaves out what nothing in the file uses any more."""
        live = {a for m in self.scene["meshes"] for q in m["primitives"] for a in [*q["attributes"].values(), q["indices"]]}
        kept = sorted(live)
        new = {a: i for i, a in enumerate(kept)}
        views = sorted({self.scene["accessors"][a]["bufferView"] for a in kept})
        place = {v: i for i, v in enumerate(views)}
        self.scene["accessors"] = [self.scene["accessors"][a] for a in kept]
        for a in self.scene["accessors"]:
            a["bufferView"] = place[a["bufferView"]]
        self.views = [self.views[v] for v in views]
        self.scene["bufferViews"] = [self.scene["bufferViews"][v] for v in views]
        for m in self.scene["meshes"]:
            for q in m["primitives"]:
                q["attributes"] = {k: new[a] for k, a in q["attributes"].items()}
                q["indices"] = new[q["indices"]]

    def write(self, path):
        out = bytearray()
        for view, piece in zip(self.scene["bufferViews"], self.views):
            out += bytes(-len(out) % 4)
            view["byteOffset"], view["byteLength"] = len(out), len(piece)
            out += piece
        out += bytes(-len(out) % 4)
        self.scene["buffers"][0]["byteLength"] = len(out)
        words = json.dumps(self.scene, separators=(",", ":")).encode()
        words += b" " * (-len(words) % 4)
        open(path, "wb").write(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(words) + len(out), len(words), b"JSON") + words + struct.pack("<I4s", len(out), b"BIN\0") + out)

    def node(self, name):
        return next(n for n in self.scene["nodes"] if n.get("name") == name)

    def places(self, name):
        node = self.node(name)
        part = self.scene["meshes"][node["mesh"]]["primitives"][0]
        return self.read(part["attributes"]["POSITION"]) / 32767 * node["extras"]["size"] + node["translation"], self.read(part["indices"]).reshape(-1, 3)


def pieces(places, triangles):
    """The triangles, piece by piece of what hangs together."""
    _, same = np.unique(np.round(places, 5), axis=0, return_inverse=True)
    same = same.reshape(-1)
    parent = np.arange(same.max() + 1)

    def root(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b, c in same[triangles]:
        parent[root(b)] = root(a)
        parent[root(c)] = root(a)
    groups = {}
    for i, t in enumerate(same[triangles]):
        groups.setdefault(root(t[0]), []).append(i)
    return [np.array(g) for g in groups.values()]


class Shape:
    """Solids with every edge rounded, in the file's own frame: x left, y up, z ahead, metres."""

    def __init__(self):
        self.places, self.normals = [], []

    def solid(self, rings, edge=0.0008, steps=2):
        """A skin over rings of corners, closed at both ends. Each ring goes round the same way."""
        m = bmesh.new()
        rows = [[m.verts.new(Vector(p)) for p in ring] for ring in rings]
        n = len(rows[0])
        for a, b in zip(rows, rows[1:]):
            for k in range(n):
                m.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
        m.faces.new(rows[0][::-1])
        m.faces.new(rows[-1])
        bmesh.ops.recalc_face_normals(m, faces=m.faces)
        if edge:
            sharp = [e for e in m.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > 0.6]
            bmesh.ops.bevel(m, geom=sharp, offset=edge, segments=steps, profile=0.5, affect="EDGES", clamp_overlap=True)
        bmesh.ops.triangulate(m, faces=m.faces)
        # The large faces decide how a corner is lit, so they stay flat and only the edge is round.
        for v in m.verts:
            total = sum((f.normal * f.calc_area() for f in v.link_faces), Vector())
            v.normal = total.normalized() if total.length > 0 else v.link_faces[0].normal
        for f in m.faces:
            flat = f.calc_area() > 4e-6 and len({tuple(round(c, 3) for c in v.normal) for v in f.verts}) == 1
            for v in f.verts:
                self.places.append(tuple(v.co))
                self.normals.append(tuple(f.normal if flat else v.normal))
        m.free()

    def box(self, middle, axes, half, edge=0.0008):
        c, (u, v, w), (a, b, d) = Vector(middle), [Vector(x).normalized() for x in axes], half
        ring = lambda z: [c + u * x + v * y + w * z for x, y in ((-a, -b), (a, -b), (a, b), (-a, b))]
        self.solid([ring(-d), ring(d)], edge)

    def screw(self, at, out, radius=0.0026, high=0.0014, sides=12):
        """A low round head with a slot of its own colour left out: nobody sees one from the seat."""
        o = Vector(out).normalized()
        u = o.orthogonal().normalized()
        v = o.cross(u)
        angles = [2 * np.pi * k / sides for k in range(sides)]
        ring = lambda r, z: [Vector(at) + (u * np.cos(a) + v * np.sin(a)) * r + o * z for a in angles]
        self.solid([ring(radius, -0.001), ring(radius, high * 0.6), ring(radius * 0.72, high)], 0)


def edge_of_glass(file):
    """The left edge of the head-up display's glass from the bottom to the top, and its upper edge from the left to the right."""
    places, triangles = file.places("hud_glass")
    low = places[:, 1].min()
    side = []
    # Where the rim begins: as high as the glass is at its outermost corner.
    corner = places[places[:, 0] > places[:, 0].max() - 0.002][:, 1].max()
    for y in np.linspace(low + 0.004, corner - 0.0004, 12):
        # Edges are straight between corners: take the outline of all triangles at this height.
        best = None
        for t in triangles:
            p = places[t]
            for a, b in ((0, 1), (1, 2), (2, 0)):
                if (p[a, 1] - y) * (p[b, 1] - y) < 0:
                    k = (y - p[a, 1]) / (p[b, 1] - p[a, 1])
                    q = p[a] + (p[b] - p[a]) * k
                    if best is None or q[0] > best[0]:
                        best = q
        if best is not None:
            side.append(best)
    top = []
    for x in np.linspace(0.97 * side[-1][0], -0.97 * side[-1][0], 34):
        best = None
        for t in triangles:
            p = places[t]
            for a, b in ((0, 1), (1, 2), (2, 0)):
                if (p[a, 0] - x) * (p[b, 0] - x) < 0:
                    k = (x - p[a, 0]) / (p[b, 0] - p[a, 0])
                    q = p[a] + (p[b] - p[a]) * k
                    if best is None or q[1] > best[1]:
                        best = q
        if best is not None:
            top.append(best)
    # From corner to corner: nothing crosses the glass exactly at its ends.
    end = side[-1]
    return np.array(side), np.array([end, *top, end * [-1, 1, 1]])


def hud_arms(file, places, triangles):
    """The glass stands between two thin arms, which the pilot sees edge-on, as he does in the real ones: a plate four
    millimetres wide and as deep as a hand at its foot, small clips that hold the glass, and a fine rim along the top."""
    keep = [g for g in pieces(places, triangles) if abs(places[triangles[g]].reshape(-1, 3)[:, 0].mean()) < 0.03 and places[triangles[g]].reshape(-1, 3)[:, 1].max() < -0.15]
    shape = Shape()
    side, top = edge_of_glass(file)
    for s in (1.0, -1.0):
        line = [Vector((p[0] * s, p[1], p[2])) for p in side]
        # Carry the foot down into the housing.
        line = [line[0] + (line[0] - line[1]).normalized() * 0.022] + line
        rings = []
        for i, p in enumerate(line):
            t = i / (len(line) - 1)
            along = (line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)]).normalized()
            sight = (p - p.project(along)).normalized()
            out = along.cross(sight).normalized()
            out = out if out.x * s > 0 else -out
            wide = 0.0040 + 0.0035 * max(0.0, 1.0 - t / 0.16) ** 1.5
            deep = 0.010 + 0.040 * (1.0 - t) ** 1.7
            a, b = p + out * 0.0008 - sight * 0.0035, p + out * (0.0008 + wide) - sight * 0.0035
            rings.append([a, b, b + sight * deep, a + sight * deep] if s > 0 else [b, a, a + sight * deep, b + sight * deep])
        shape.solid(rings, 0.0009)
        for t in (0.22, 0.58, 0.93):
            k = t * (len(line) - 1)
            i = min(int(k), len(line) - 2)
            p = line[i].lerp(line[i + 1], k - i)
            along = (line[i + 1] - line[i]).normalized()
            sight = (p - p.project(along)).normalized()
            out = along.cross(sight).normalized()
            out = out if out.x * s > 0 else -out
            shape.box(p - sight * 0.0042 - out * 0.0006, (out, along, sight), (0.0036, 0.0042, 0.0008), 0.0005)
            shape.screw(p - sight * 0.0050 + out * 0.0014, -sight, 0.0015, 0.0008)
        # The foot: a small casting with two bolts, on the housing.
        foot = line[1]
        shape.solid([[(foot.x + s * dx * s1, y, z) for dx, z, s1 in ((-0.006 * k, foot.z - 0.014 * k, 1), (0.013 * k, foot.z - 0.014 * k, 1), (0.013 * k, foot.z + 0.040, 1), (-0.006 * k, foot.z + 0.040, 1))][:: 1 if s > 0 else -1]
                     for y, k in ((-0.200, 1.25), (-0.186, 1.2), (-0.172, 0.72), (-0.160, 0.55))], 0.0014)
    # The rim along the top is as fine as the arms are at their ends.
    rings = []
    line = [Vector(p) for p in top]
    for i, p in enumerate(line):
        along = (line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)]).normalized()
        sight = (p - p.project(along)).normalized()
        up = sight.cross(along).normalized()
        up = up if up.y > 0 else -up
        a, b = p - up * 0.0004 - sight * 0.0025, p + up * 0.0021 - sight * 0.0025
        rings.append([a, b, b + sight * 0.006, a + sight * 0.006])
    shape.solid(rings, 0.0005, 1)
    return keep, shape


def lens(source, target, name):
    """The glass the projector looks up through, in the middle of the coaming under the display."""
    file = File(source)
    node = file.node(name)
    parts = file.scene["meshes"][node["mesh"]]["primitives"]
    places, triangles = file.places(name)
    chosen = []
    for g in pieces(places, triangles):
        p = places[triangles[g]].reshape(-1, 3)
        if np.ptp(p[:, 1]) < 0.002 and -0.151 < p[:, 1].mean() < -0.140 and 0.12 < np.ptp(p[:, 0]) < 0.155 and p[:, 2].min() > 0.45:
            chosen.append(g)
    chosen = np.concatenate(chosen)
    part = parts[0]
    file.scene["materials"].append({"name": "visor"})
    used, index = np.unique(triangles[chosen], return_inverse=True)
    attributes = {}
    for key, a in part["attributes"].items():
        values = file.read(a)[used].copy()
        if key == "TEXCOORD_0":
            values[:] = BLACK
        old = file.scene["accessors"][a]
        more = {"min": values.min(0).tolist(), "max": values.max(0).tolist()} if key == "POSITION" else {}
        attributes[key] = file.add(values, old["componentType"], old["type"], **more)
    parts.append({"attributes": attributes, "indices": file.add(index.reshape(-1).astype(np.uint16), 5123, "SCALAR"), "material": len(file.scene["materials"]) - 1})
    part["indices"] = file.add(np.delete(triangles, chosen, axis=0).ravel().astype(np.uint16), 5123, "SCALAR")
    file.tidy()
    file.write(target)
    print(f"{name}: {len(chosen)} triangles are glass now")


def graft(source, target, name, maker):
    file = File(source)
    node = file.node(name)
    mesh = file.scene["meshes"][node["mesh"]]
    part = mesh["primitives"][0]
    assert len(mesh["primitives"]) == 1, "one material at a time"
    places, triangles = file.places(name)
    normals = file.read(part["attributes"]["NORMAL"]) / 32767
    coords = file.read(part["attributes"]["TEXCOORD_0"])
    keep, shape = maker(file, places, triangles)
    stay = triangles[np.concatenate(keep)] if keep else np.zeros((0, 3), int)
    # The dot that the largest of the old triangles shows.
    span = places[triangles]
    largest = triangles[np.argmax(np.linalg.norm(np.cross(span[:, 1] - span[:, 0], span[:, 2] - span[:, 0]), axis=1))]
    dot = coords[largest].astype(float).mean(0)
    p = np.concatenate([places[stay.ravel()], np.array(shape.places)])
    n = np.concatenate([normals[stay.ravel()], np.array(shape.normals)])
    c = np.concatenate([coords[stay.ravel()], np.tile(dot, (len(shape.places), 1)).astype(np.uint16)])
    # Turn every new triangle to the side its corners face.
    face = np.cross(p[1::3] - p[0::3], p[2::3] - p[0::3])
    wrong = np.einsum("ij,ij->i", face, n[0::3] + n[1::3] + n[2::3]) < 0
    order = np.arange(len(p)).reshape(-1, 3)
    order[wrong] = order[wrong][:, [0, 2, 1]]
    local = p - np.array(node["translation"])
    size = float(np.abs(local).max())
    packed = np.concatenate([np.round(local / size * 32767).astype(np.int32), np.round(n * 32767).astype(np.int32), c.astype(np.int32)], axis=1)
    rows, index = np.unique(packed, axis=0, return_inverse=True)
    index = index.reshape(-1)[order]
    good = (index[:, 0] != index[:, 1]) & (index[:, 1] != index[:, 2]) & (index[:, 0] != index[:, 2])
    index = index[good].ravel()
    node["extras"]["size"] = size
    places16 = rows[:, :3].astype(np.int16)
    part["attributes"] = {
        "POSITION": file.add(places16, 5122, "VEC3", min=places16.min(0).tolist(), max=places16.max(0).tolist()),
        "NORMAL": file.add(rows[:, 3:6].astype(np.int16), 5122, "VEC3"),
        "TEXCOORD_0": file.add(rows[:, 6:8].astype(np.uint16), 5123, "VEC2"),
    }
    part["indices"] = file.add(index.astype(np.uint16), 5123, "SCALAR")
    file.tidy()
    file.write(target)
    print(f"{name}: {len(triangles)} triangles before, {len(index) // 3} now, of which {len(stay)} stayed")


if __name__ == "__main__":
    source, target, name, maker = sys.argv[sys.argv.index("--") + 1 :]
    lens(source, target, name) if maker == "lens" else graft(source, target, name, globals()[maker])
