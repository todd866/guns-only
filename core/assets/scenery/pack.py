#!/usr/bin/env python3
"""Turn the scenery kit's glTF files into scenery.gws, the one file the renderer reads.

    python3 pack.py KIT_DIRECTORY

Little endian. "GWSCENE1", u32 items, u32 vertices, u32 indices, u32 zero; then for each item 32 bytes
of name and, for the near and the far version, u32 first index and u32 index count; then the vertices
and the u32 indices. A vertex is 20 bytes: position, 3 x f32, metres, in the game's axes (x right,
y up, z forward); normal, 3 x i8; material, i8, numbered as in MATERIALS; colour, 3 x u8, the square
root of linear light; and u8 openness to the sky.

The kit's far broadleaf trees are a few large shards, made for shadows, and a wood of them looks
jagged. Rounder ones from an earlier kit look like a canopy, so those stay as they are in the
scenery.gws that is being replaced.

Leaves hold only how light or dark each one is, half being average. Their colour is chosen in the
game, because it changes with the season and from tree to tree.
"""
import json
import os
import struct
import sys

MATERIALS = ["foliage", "wood", "wall", "stone", "concrete", "roof", "metal", "glass"]
ITEMS = """spruce_tall_a spruce_tall_b spruce_young_a spruce_young_b beech_a beech_b oak_a oak_b birch_a birch_b
poplar_a poplar_b willow_a willow_b bush_a bush_b dead_tree_a dead_tree_b house_a house_b house_c house_d barn_long
church_wooden farm_ruin grain_silos water_tower hardened_shelter hangar_arched control_tower windsock papi_box
approach_light_mast fuel_truck tug arresting_gear gate_chainlink horse horse_grazing hay_bale""".split()
# Loose leaves show their shaded sides and the dark between them, so they are made lighter, and the round
# crowns that take over from them farther off match.
LOOSE = 1.35
ROUND = ("beech", "oak", "birch", "poplar", "willow", "bush")


def read(path):
    data = open(path, "rb").read()
    size = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + size])
    return doc, data[28 + size:]


def column(doc, blob, index):
    a = doc["accessors"][index]
    v = doc["bufferViews"][a["bufferView"]]
    n = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
    code = {5123: "H", 5125: "I", 5126: "f"}[a["componentType"]]
    start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    flat = struct.unpack_from(f"<{n * a['count']}{code}", blob, start)
    return [flat[i:i + n] for i in range(0, len(flat), n)]


def turn(q, v):
    x, y, z, w = q
    t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
    return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])


def luma(c):
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def load(path, lighter=1):
    """Every part in its resting place, as one list of vertices and one of indices."""
    doc, blob = read(path)
    corners, indices = [], []

    def visit(index, place):
        node = doc["nodes"][index]
        if any(abs(s - 1) > 1e-6 for s in node.get("scale", (1, 1, 1))):
            sys.exit(f"{path}: scaled nodes are not supported")
        here = place + [(node.get("rotation", (0, 0, 0, 1)), node.get("translation", (0, 0, 0)))]

        def moved(v, shift):
            for q, t in reversed(here):
                v = turn(q, v)
                if shift:
                    v = tuple(a + b for a, b in zip(v, t))
            return v
        for part in doc["meshes"][node["mesh"]]["primitives"] if "mesh" in node else []:
            material = MATERIALS.index(doc["materials"][part["material"]]["name"])
            first, at = len(corners), part["attributes"]
            for p, n, c in zip(*(column(doc, blob, at[k]) for k in ("POSITION", "NORMAL", "COLOR_0"))):
                corners.append((moved(p, True), moved(n, False), material, [x / 65535 for x in c]))
            indices.extend(first + i for (i,) in column(doc, blob, part["indices"]))
        for child in node.get("children", []):
            visit(child, here)
    for root in doc["scenes"][doc.get("scene", 0)]["nodes"]:
        visit(root, [])
    leaves = [luma(c) for _, _, m, c in corners if m == 0]
    usual = sum(leaves) / len(leaves) if leaves else 1
    out = bytearray()
    for p, n, m, c in corners:
        rgb = [luma(c) / usual * 0.25 * lighter] * 3 if m == 0 else c[:3]
        byte = lambda x: max(0, min(255, round(x * 255)))  # noqa: E731
        # glTF is right-handed and the game is left-handed, so x changes sign.
        out += struct.pack("<3f4b4B", -p[0], p[1], p[2], *(max(-127, min(127, round(x * 127))) for x in (-n[0], n[1], n[2])), m,
                           *(byte(x ** 0.5) for x in rgb), byte(c[3] ** (1 / lighter ** 2) if m == 0 else c[3]))
    return out, len(corners), indices


def far_versions(path):
    """The far version of every item in a finished file, as `load` gives them."""
    data = open(path, "rb").read()
    items, corners, count = struct.unpack_from("<3I", data, 8)
    vertices = 24 + items * 48
    indices = struct.unpack_from(f"<{count}I", data, vertices + corners * 20)
    found = {}
    for i in range(items):
        name, _, _, first, n = struct.unpack_from("<32s4I", data, 24 + i * 48)
        used = indices[first:first + n]
        low, high = min(used), max(used) + 1
        found[name.rstrip(b"\0").decode()] = (data[vertices + low * 20:vertices + high * 20], high - low, [k - low for k in used])
    return found


def main():
    kit = os.path.join(sys.argv[1], "items")
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenery.gws")
    kept = far_versions(out)
    vertices, indices, table, count = bytearray(), [], b"", 0
    for name in ITEMS:
        spans = []
        for level in (0, 1):
            keep = level == 1 and name.startswith(ROUND)
            block, n, ix = kept[name] if keep else load(os.path.join(kit, f"{name}_lod{level}.glb"), LOOSE if name.startswith(ROUND) else 1)
            spans += [len(indices), len(ix)]
            indices.extend(count + i for i in ix)
            vertices += block
            count += n
        table += struct.pack("<32s4I", name.encode(), *spans)
    with open(out, "wb") as f:
        f.write(b"GWSCENE1" + struct.pack("<4I", len(ITEMS), count, len(indices), 0) + table + vertices + struct.pack(f"<{len(indices)}I", *indices))
    print(f"{out}: {len(ITEMS)} items, {count} vertices, {len(indices) // 3} triangles, {os.path.getsize(out)} bytes")


main()
