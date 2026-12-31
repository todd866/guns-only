"""Build the resort grids from the Alaska pack and projected OSM ways.

Run from the checkout root with zstd, numpy and scipy installed.
alyeska.tsv is the ODbL extract described in core/assets/world/ATTRIBUTION.md.
Columns are way ID, name, lift type or difficulty, then (north, west) metres.
"""
import math
import struct
import subprocess
from pathlib import Path

import numpy as np
from scipy.ndimage import distance_transform_edt

dest = Path("core/crates/guns-app/src/wheels/winter")
pack = Path("core/assets/world/alaska.gwp").read_bytes()
nodes = {}
for i in range(struct.unpack_from("<I", pack, 12)[0]):
    layer, level, x, y, n, offset, size, _, base, step = struct.unpack_from(
        "<BBHHHQIIff", pack, 32 + 40 * i
    )
    if layer or level or x != 8 or y not in (2, 3):
        continue
    data = subprocess.check_output(["zstd", "-dc"], input=pack[offset:offset + size])
    for j in range(n):
        delta = 0
        for k in range(n):
            p = j * n + k
            z = data[p] + 256 * data[p + n * n]
            delta += (z >> 1) ^ -(z & 1)
            east = (x * n + k) * 30 - 61440
            north = (y * n + j) * 30 - 61440
            nodes[east, north] = delta * step + (nodes[east, north - 30] if j else base)

with (dest / "elevation.bin").open("wb") as out:
    for z in range(-900, 3001, 30):
        for x in range(-1800, 2101, 30):
            out.write(struct.pack("<f", nodes[4410 - z, -39000 + x]))

mask = np.ones((651, 651), dtype=bool)
for row in Path(__file__).with_suffix(".tsv").read_text().splitlines():
    points = [tuple(map(int, p.split(","))) for p in row.split("\t")[3:]]
    for a, b in zip(points, points[1:]):
        x, z = np.linspace(a, b, 1 + math.ceil(math.dist(a, b) / 2)).T
        mask[np.rint((z + 900) / 6).astype(int), np.rint((x + 1800) / 6).astype(int)] = False
distance = distance_transform_edt(mask) * 6
np.minimum(255, distance).astype("u1").tofile(dest / "distance.bin")
